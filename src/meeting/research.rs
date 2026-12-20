//! Labs › Meeting research: a spoken phrase heard on the microphone starts
//! one read-only research request in a per-meeting OpenCode session and shows
//! the answer on a research card beside the recording capsule.
//!
//! The detector is deterministic: it scans only newly completed microphone
//! speech, matches the phrase on word boundaries ignoring case and
//! punctuation, applies a cooldown, and treats trailing words in the same
//! utterance as the explicit question. The controller owns the per-meeting
//! session, cancels any in-flight request when a new trigger replaces it, and
//! clears the card on close, meeting stop, lab off, and quit. Nothing here
//! logs transcript text, questions, answers, or source links.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use super::TranscriptEntry;

mod context;
mod detector;
mod lifecycle;
mod metadata;
pub mod opencode;
mod request;

pub use context::{DEFAULT_PHRASE, build_prompt};
pub use detector::Detector;
#[cfg(test)]
pub(crate) use lifecycle::LabGuard;
#[cfg(test)]
pub(crate) use lifecycle::cancel_all;
pub(crate) use lifecycle::{cancel_all_async, cancel_all_until, lab_enabled, reconcile_lab};
pub use metadata::{MeetingMetadata, load_metadata};
pub use request::{Deadline, Failure, RequestContext, SessionId};

/// Minimum wait before a repeated microphone recognition of the phrase can
/// start another research request.
pub const TRIGGER_COOLDOWN: Duration = Duration::from_secs(3);

/// Overall deadline for one research request (session creation plus agent
/// answer).
pub const REQUEST_TIMEOUT: Duration = Duration::from_secs(120);

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CardStatus {
    Working,
    Complete { answer: String },
    Failed(Failure),
}

/// The visible research card's content.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Card {
    pub question: Option<String>,
    pub status: CardStatus,
}

/// A card change stamped with the controller generation so late callbacks
/// from a dismissed or replaced request can be rejected.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CardUpdate {
    pub generation: u64,
    pub card: Option<Card>,
}

/// A stated research question, trimmed, or `None` when absent or blank.
pub(crate) fn normalized_question(question: Option<&str>) -> Option<&str> {
    question
        .map(str::trim)
        .filter(|question| !question.is_empty())
}

impl Card {
    fn working(question: Option<String>) -> Self {
        Self {
            question,
            status: CardStatus::Working,
        }
    }

    /// Marks the card failed while keeping its explicit question.
    pub(super) fn fail(&mut self, failure: Failure) {
        self.status = CardStatus::Failed(failure);
    }

    /// Applies a completed reply, keeping the explicit question when the
    /// user stated one and otherwise using the agent's interpreted question.
    pub(super) fn apply_reply(
        &mut self,
        explicit_question: Option<&str>,
        raw: &str,
    ) -> Result<(), Failure> {
        let (parsed_question, answer) = context::parse_reply(raw);
        let question = normalized_question(explicit_question)
            .map(str::to_owned)
            .or(parsed_question)
            .or_else(|| self.question.clone());
        self.question = question;
        if answer.trim().is_empty() {
            return Err(Failure::EmptyAnswer);
        }
        self.status = CardStatus::Complete { answer };
        Ok(())
    }
}

/// A detected research trigger: the explicit trailing question when one was
/// spoken in the same utterance.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Trigger {
    pub question: Option<String>,
}

/// The agent port the controller drives: one per-meeting OpenCode session,
/// one prompt at a time, interrupted when replaced or closed.
pub trait Agent: Send + Sync {
    fn create_session(
        &self,
        title: &str,
        request: RequestContext<'_>,
    ) -> Result<SessionId, Failure>;

    fn ask(
        &self,
        session: &SessionId,
        prompt: &str,
        request: RequestContext<'_>,
    ) -> Result<String, Failure>;

    fn interrupt(&self, session: &SessionId);
}

struct ActiveRequest {
    agent: Arc<dyn Agent>,
    cancel: AtomicBool,
    session: Mutex<Option<SessionId>>,
    /// Set once the worker reaches its prompt so cancelling a request that
    /// never started never interrupts the shared session.
    prompted: AtomicBool,
}

impl ActiveRequest {
    fn session(&self) -> Option<SessionId> {
        self.session
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }

    fn set_session(&self, session: &SessionId) {
        *self
            .session
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(session.clone());
    }

    fn mark_prompted(&self) {
        self.prompted.store(true, Ordering::Release);
    }

    fn has_prompted(&self) -> bool {
        self.prompted.load(Ordering::Acquire)
    }
}

#[derive(Default)]
struct State {
    meeting_id: Option<String>,
    detector: Detector,
    session: Option<SessionId>,
    active: Option<Arc<ActiveRequest>>,
    card: Option<Card>,
    generation: u64,
    /// A cancelled request may still be running remotely on this shared
    /// session; the next prompt interrupts it before posting its own.
    pending_interrupt: Option<SessionId>,
}

struct InterruptTarget {
    agent: Arc<dyn Agent>,
    session: SessionId,
    /// Once a request at or after this generation has prompted the same
    /// shared session, this interrupt is obsolete: the newer request
    /// interrupted the old run before posting its own prompt.
    before_generation: u64,
}

struct ClearOutcome {
    generation: u64,
    card_cleared: bool,
    interrupt: Option<InterruptTarget>,
}

impl State {
    /// Advances the generation, cancels and forgets the active request, and
    /// records that its shared session needs an interrupt when it may have
    /// reached its prompt.
    fn cancel_active(&mut self) -> Option<InterruptTarget> {
        self.generation = self.generation.wrapping_add(1);
        let active = self.active.take()?;
        active.cancel.store(true, Ordering::Release);
        let session = active.session()?;
        if !active.has_prompted() {
            return None;
        }
        self.pending_interrupt = Some(session.clone());
        Some(InterruptTarget {
            agent: Arc::clone(&active.agent),
            session,
            before_generation: self.generation,
        })
    }

    /// Resets matching and clears the card after cancelling any active work.
    fn clear_work(&mut self) -> ClearOutcome {
        self.detector.reset();
        let interrupt = self.cancel_active();
        let generation = self.generation;
        let card_cleared = self.card.take().is_some();
        ClearOutcome {
            generation,
            card_cleared,
            interrupt,
        }
    }
}

struct ControllerInner {
    agent: Arc<dyn Agent>,
    on_card: Arc<dyn Fn(CardUpdate) + Send + Sync>,
    state: Mutex<State>,
    /// Set when the owning recording begins stopping, so no later tick of the
    /// same controller can prime or trigger again.
    halted: AtomicBool,
    /// Serializes lazy session creation so concurrent triggers for one
    /// meeting still reuse a single research session.
    session_create: Mutex<()>,
    /// Serializes prompt submission and remote interrupts for the shared
    /// meeting session so a delayed interrupt never lands after a newer
    /// prompt.
    remote_gate: Mutex<()>,
}

impl ControllerInner {
    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn notify(&self, generation: u64, card: Option<Card>) {
        (self.on_card)(CardUpdate { generation, card });
    }

    fn generation(&self) -> u64 {
        self.lock().generation
    }

    fn prime(&self, meeting_id: &str, entries: &[TranscriptEntry]) {
        let mut state = self.lock();
        state.meeting_id = Some(meeting_id.to_owned());
        state.detector.prime(entries);
    }

    fn interrupt_under_gate(
        self: &Arc<Self>,
        resolve: impl FnOnce(&State) -> Option<(Arc<dyn Agent>, SessionId)>,
    ) -> bool {
        let _gate = self
            .remote_gate
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let target = {
            let mut state = self.lock();
            let target = resolve(&state);
            if let Some((_, session)) = &target
                && state.pending_interrupt.as_ref() == Some(session)
            {
                state.pending_interrupt = None;
            }
            target
        };
        let Some((agent, session)) = target else {
            return false;
        };
        agent.interrupt(&session);
        true
    }

    /// Sends an interrupt under the remote gate, skipping it once a newer
    /// request on the same shared session has taken over.
    fn spawn_interrupt(self: &Arc<Self>, target: InterruptTarget) {
        let inner = Arc::clone(self);
        let _ = std::thread::Builder::new()
            .name("hex-meeting-research-interrupt".into())
            .spawn(move || {
                inner.interrupt_under_gate(|state| {
                    if state.generation > target.before_generation
                        && state.session.as_ref() == Some(&target.session)
                    {
                        None
                    } else {
                        Some((Arc::clone(&target.agent), target.session.clone()))
                    }
                });
            });
    }

    fn finish(
        self: &Arc<Self>,
        identity: &RequestIdentity,
        session: Option<&SessionId>,
        result: Result<&str, Failure>,
    ) {
        let (notify, interrupt) = {
            let mut state = self.lock();
            if !identity.is_current(&state) {
                return;
            }
            state.active = None;
            let explicit = state.card.as_ref().and_then(|card| card.question.clone());
            let mut card = state
                .card
                .clone()
                .unwrap_or_else(|| Card::working(explicit.clone()));
            let mut interrupt = None;
            match result {
                Ok(raw) => {
                    if let Err(failure) = card.apply_reply(explicit.as_deref(), raw) {
                        card.fail(failure);
                    }
                }
                Err(failure) => {
                    if let Some(session) = session {
                        if failure == Failure::SessionLost
                            && state.session.as_ref() == Some(session)
                        {
                            state.session = None;
                        }
                        if failure == Failure::TimedOut && state.session.as_ref() == Some(session) {
                            state.session = None;
                            state.pending_interrupt = None;
                            interrupt = Some(InterruptTarget {
                                agent: Arc::clone(&self.agent),
                                session: session.clone(),
                                before_generation: state.generation,
                            });
                        }
                    }
                    card.fail(failure);
                }
            }
            state.card = Some(card.clone());
            (Some(card), interrupt)
        };
        if let Some(target) = interrupt {
            self.spawn_interrupt(target);
        }
        if let Some(card) = notify {
            self.notify(identity.generation, Some(card));
        }
    }

    /// Turns matching off immediately: cancels in-flight work, interrupts
    /// its remote session, clears the card, and resets the detector so
    /// re-enabling never replays old speech.
    pub(super) fn lab_off_now(self: &Arc<Self>) {
        let (generation, cleared, interrupt) = {
            let mut state = self.lock();
            let outcome = state.clear_work();
            let interrupt = self.take_interrupt(&mut state, outcome.interrupt);
            (outcome.generation, outcome.card_cleared, interrupt)
        };
        if let Some(target) = interrupt {
            self.spawn_interrupt(target);
        }
        if cleared {
            self.notify(generation, None);
        }
    }

    /// Halts for app quit, cancels in-flight work, and clears the card
    /// callback. Returns any remote interrupt for [`cancel_all_until`] to
    /// spawn within its bounded quit budget.
    pub(super) fn quit_now(self: &Arc<Self>) -> Option<InterruptTarget> {
        let (generation, cleared, interrupt) = {
            let mut state = self.lock();
            self.halted.store(true, Ordering::Release);
            self.reset_work(&mut state)
        };
        if cleared {
            self.notify(generation, None);
        }
        interrupt
    }

    /// Spawns any remote interrupt that a terminal cancellation would
    /// otherwise leave owed: the cancelled active request's own session, or a
    /// superseded request's pending interrupt when the replacement never
    /// reached its prompt.
    fn take_interrupt(
        &self,
        state: &mut State,
        interrupt: Option<InterruptTarget>,
    ) -> Option<InterruptTarget> {
        if interrupt.is_some() {
            state.pending_interrupt = None;
            return interrupt;
        }
        state
            .pending_interrupt
            .take()
            .map(|session| InterruptTarget {
                agent: Arc::clone(&self.agent),
                session,
                before_generation: state.generation,
            })
    }

    /// Shared terminal reset for Stop and app quit: cancels active work,
    /// resolves any owed remote interrupt, and forgets the meeting and
    /// session.
    fn reset_work(&self, state: &mut State) -> (u64, bool, Option<InterruptTarget>) {
        let outcome = state.clear_work();
        let interrupt = self.take_interrupt(state, outcome.interrupt);
        state.session = None;
        state.meeting_id = None;
        state.pending_interrupt = None;
        (outcome.generation, outcome.card_cleared, interrupt)
    }

    fn observe(
        self: &Arc<Self>,
        meeting_id: &str,
        entries: &[TranscriptEntry],
        metadata: &MeetingMetadata,
        now: Instant,
    ) -> bool {
        if self.halted.load(Ordering::Acquire) {
            return false;
        }
        let mut interrupt = None;
        let mut clear = None;
        let mut working_update = None;
        let plan = {
            let mut state = self.lock();
            if !lab_enabled() {
                let outcome = state.clear_work();
                interrupt = self.take_interrupt(&mut state, outcome.interrupt);
                if outcome.card_cleared {
                    clear = Some(outcome.generation);
                }
                None
            } else {
                if state.meeting_id.as_deref() != Some(meeting_id) {
                    let outcome = state.clear_work();
                    let resolved = self.take_interrupt(&mut state, outcome.interrupt);
                    state.meeting_id = Some(meeting_id.to_owned());
                    state.session = None;
                    state.pending_interrupt = None;
                    interrupt = resolved;
                    if outcome.card_cleared {
                        clear = Some(outcome.generation);
                    }
                }
                let trigger = state.detector.observe(entries, DEFAULT_PHRASE, now);
                trigger.map(|trigger| {
                    let _ = state.cancel_active();
                    let generation = state.generation;
                    let explicit =
                        normalized_question(trigger.question.as_deref()).map(str::to_owned);
                    let card = Card::working(explicit.clone());
                    let prompt = build_prompt(metadata, entries, explicit.as_deref());
                    let title = research_title(&metadata.title);
                    let request = Arc::new(ActiveRequest {
                        agent: Arc::clone(&self.agent),
                        cancel: AtomicBool::new(false),
                        session: Mutex::new(state.session.clone()),
                        prompted: AtomicBool::new(false),
                    });
                    state.active = Some(Arc::clone(&request));
                    state.card = Some(card.clone());
                    working_update = Some(CardUpdate {
                        generation,
                        card: Some(card.clone()),
                    });
                    RequestPlan {
                        identity: RequestIdentity {
                            generation,
                            meeting_id: meeting_id.to_owned(),
                        },
                        request,
                        deadline: Deadline::after(REQUEST_TIMEOUT),
                        prompt,
                        title,
                    }
                })
            }
        };
        if let Some(generation) = clear {
            self.notify(generation, None);
        }
        if let Some(target) = interrupt {
            self.spawn_interrupt(target);
        }
        let Some(plan) = plan else {
            return false;
        };
        if let Some(update) = working_update {
            self.notify(update.generation, update.card);
        }
        lifecycle::register_active(&plan.request);
        let inner = Arc::clone(self);
        let _ = std::thread::Builder::new()
            .name("hex-meeting-research".into())
            .spawn(move || run_request(inner, plan));
        true
    }

    fn dismiss(self: &Arc<Self>) -> u64 {
        let (generation, interrupt) = {
            let mut state = self.lock();
            state.card = None;
            let interrupt = state.cancel_active();
            let interrupt = self.take_interrupt(&mut state, interrupt);
            (state.generation, interrupt)
        };
        if let Some(target) = interrupt {
            self.spawn_interrupt(target);
        }
        generation
    }

    fn stop(self: &Arc<Self>) {
        let interrupt = {
            let mut state = self.lock();
            let (_, _, interrupt) = self.reset_work(&mut state);
            interrupt
        };
        if let Some(target) = interrupt {
            self.spawn_interrupt(target);
        }
    }

    fn halt(self: &Arc<Self>) {
        self.halted.store(true, Ordering::Release);
        self.stop();
    }
}

/// One request attempt's controller generation and meeting id, so a request
/// plan and its late completion can be checked against the current state.
#[derive(Clone, Debug, Eq, PartialEq)]
struct RequestIdentity {
    generation: u64,
    meeting_id: String,
}

impl RequestIdentity {
    fn is_current(&self, state: &State) -> bool {
        state.generation == self.generation
            && state.meeting_id.as_deref() == Some(self.meeting_id.as_str())
    }
}

struct RequestPlan {
    identity: RequestIdentity,
    request: Arc<ActiveRequest>,
    deadline: Deadline,
    prompt: String,
    title: String,
}

impl RequestPlan {
    fn is_current(&self, state: &State) -> bool {
        self.identity.is_current(state)
    }
}

/// The per-meeting research session controller: owns the spoken detector,
/// reuses one OpenCode research session per meeting, and replaces the active
/// request when a new trigger arrives.
#[derive(Clone)]
pub struct Controller {
    inner: Arc<ControllerInner>,
}

impl Controller {
    pub fn new(agent: Arc<dyn Agent>, on_card: Arc<dyn Fn(CardUpdate) + Send + Sync>) -> Self {
        let inner = Arc::new(ControllerInner {
            agent,
            on_card,
            state: Mutex::new(State::default()),
            halted: AtomicBool::new(false),
            session_create: Mutex::new(()),
            remote_gate: Mutex::new(()),
        });
        lifecycle::register_controller(&inner);
        Self { inner }
    }

    /// The controller's current card-update generation.
    pub fn generation(&self) -> u64 {
        self.inner.generation()
    }

    /// Records the current transcript edge without triggering.
    pub fn prime(&self, meeting_id: &str, entries: &[TranscriptEntry]) {
        self.inner.prime(meeting_id, entries);
    }

    /// Observes the live transcript. Returns true when a new research request
    /// started. While the lab is off nothing is matched, any active request
    /// is cancelled, the card clears, and the detector resets so re-enabling
    /// never replays old speech.
    pub fn observe(
        &self,
        meeting_id: &str,
        entries: &[TranscriptEntry],
        metadata: &MeetingMetadata,
        now: Instant,
    ) -> bool {
        self.inner.observe(meeting_id, entries, metadata, now)
    }

    /// Closes the card from the capsule's Close button: cancels any in-flight
    /// request without touching the UI thread, discards the card, keeps the
    /// meeting's research session for a later trigger, and returns the new
    /// generation so late callbacks can be rejected. The caller clears its
    /// local card; this deliberately does not invoke the card callback.
    pub fn dismiss(&self) -> u64 {
        self.inner.dismiss()
    }

    /// Stops work and clears state without invoking the card callback, for a
    /// capsule event handler that clears its own local card.
    pub fn stop(&self) {
        self.inner.stop();
    }

    /// Stops this recording's controller for good: no later observation can
    /// trigger again, even if a tick races the stop event.
    pub fn halt(&self) {
        self.inner.halt();
    }

    /// Turns matching off while keeping the meeting's research session: cancels
    /// in-flight work, invalidates late results, clears the card, and resets
    /// the detector so re-enabling never replays old speech.
    pub fn lab_off(&self) {
        self.inner.lab_off_now();
    }
}

fn research_title(meeting_title: &str) -> String {
    let title = meeting_title.trim();
    if title.is_empty() {
        "Hex research".to_owned()
    } else {
        format!("Hex research · {title}")
    }
}

fn run_request(inner: Arc<ControllerInner>, plan: RequestPlan) {
    let context = RequestContext::new(plan.deadline, &plan.request.cancel, &inner.remote_gate);
    if context.stopped() {
        return;
    }
    let session = {
        let _creating = inner
            .session_create
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let existing = {
            let state = inner.lock();
            if !plan.is_current(&state) {
                return;
            }
            state.session.clone()
        };
        match existing {
            Some(session) => session,
            None => match inner.agent.create_session(&plan.title, context) {
                Ok(session) => {
                    let mut state = inner.lock();
                    if state.meeting_id.as_deref() == Some(plan.identity.meeting_id.as_str())
                        && state.session.is_none()
                    {
                        state.session = Some(session.clone());
                    }
                    if !plan.is_current(&state) || context.stopped() {
                        return;
                    }
                    session
                }
                Err(failure) => {
                    let should_finish = {
                        let state = inner.lock();
                        plan.is_current(&state) && !context.stopped()
                    };
                    if should_finish {
                        inner.finish(&plan.identity, None, Err(failure));
                    }
                    return;
                }
            },
        }
    };
    if context.stopped() {
        return;
    }
    plan.request.set_session(&session);
    if plan.deadline.expired() {
        inner.finish(&plan.identity, Some(&session), Err(Failure::TimedOut));
        return;
    }
    let agent = Arc::clone(&inner.agent);
    inner.interrupt_under_gate(|state| {
        if !plan.is_current(state) || context.stopped() {
            return None;
        }
        state
            .pending_interrupt
            .clone()
            .map(|session| (Arc::clone(&agent), session))
    });
    if context.stopped() {
        return;
    }
    plan.request.mark_prompted();
    let result = inner.agent.ask(&session, &plan.prompt, context);
    if context.stopped() {
        return;
    }
    match result {
        Ok(reply) => inner.finish(&plan.identity, Some(&session), Ok(&reply)),
        Err(failure) => inner.finish(&plan.identity, Some(&session), Err(failure)),
    }
}

#[cfg(test)]
#[path = "research/tests.rs"]
mod tests;
