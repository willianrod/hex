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

use context::build_prompt;
pub use context::{DEFAULT_PHRASE, accepted_phrase};
use detector::Detector;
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

    /// Best-effort remote interrupt. Returns `Err(Failure::SessionLost)` when
    /// the service reports the session no longer exists, so the controller can
    /// forget its cached session id; transport failures stay silent.
    fn interrupt(&self, session: &SessionId) -> Result<(), Failure>;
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
    /// The newest transcript slice and meeting metadata observed for this
    /// recording, so a shortcut trigger between transcript ticks shares the
    /// same context and per-meeting session as the spoken trigger.
    latest_entries: Arc<[TranscriptEntry]>,
    latest_metadata: MeetingMetadata,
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

    /// Discards the card and cancels active work while keeping matching and
    /// the meeting's research session for a later trigger.
    fn dismiss_work(&mut self) -> ClearOutcome {
        let card_cleared = self.card.take().is_some();
        let interrupt = self.cancel_active();
        ClearOutcome {
            generation: self.generation,
            card_cleared,
            interrupt,
        }
    }
}

struct TerminalOutcome {
    generation: u64,
    card_cleared: bool,
    interrupt: Option<InterruptTarget>,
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
        if state.meeting_id.as_deref() != Some(meeting_id) {
            state.latest_metadata = MeetingMetadata::default();
        }
        state.meeting_id = Some(meeting_id.to_owned());
        state.latest_entries = Arc::from(entries);
        state.detector.prime(entries);
    }

    fn interrupt_under_gate(
        self: &Arc<Self>,
        resolve: impl FnOnce(&State) -> Option<(Arc<dyn Agent>, SessionId)>,
    ) {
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
            return;
        };
        if agent.interrupt(&session) == Err(Failure::SessionLost) {
            let mut state = self.lock();
            if state.session.as_ref() == Some(&session) {
                state.session = None;
            }
            if state.pending_interrupt.as_ref() == Some(&session) {
                state.pending_interrupt = None;
            }
        }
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

    /// Runs one state-locked terminal cancellation and completes its card
    /// callback and remote interrupt after releasing the lock.
    fn terminate(
        self: &Arc<Self>,
        notify: bool,
        change: impl FnOnce(&Self, &mut State) -> TerminalOutcome,
    ) -> u64 {
        let outcome = {
            let mut state = self.lock();
            change(self, &mut state)
        };
        self.finish_terminal(outcome, notify)
    }

    /// Turns matching off immediately: cancels in-flight work, interrupts
    /// its remote session, clears the card, and resets the detector so
    /// re-enabling never replays old speech.
    pub(super) fn lab_off_now(self: &Arc<Self>) {
        self.terminate(true, |inner, state| inner.clear_terminal(state));
    }

    /// Halts for app quit, cancels in-flight work, and clears the card
    /// callback. Returns any remote interrupt for [`cancel_all_until`] to
    /// spawn within its bounded quit budget.
    pub(super) fn quit_now(self: &Arc<Self>) -> Option<InterruptTarget> {
        let outcome = {
            let mut state = self.lock();
            self.halted.store(true, Ordering::Release);
            self.reset_work(&mut state)
        };
        self.notify_terminal(&outcome);
        outcome.interrupt
    }

    /// Resolves any remote interrupt that a terminal cancellation would
    /// otherwise leave owed: the cancelled active request's own session, or a
    /// superseded request's pending interrupt when the replacement never
    /// reached its prompt. Callers spawn the returned target.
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

    fn terminal_outcome(&self, state: &mut State, outcome: ClearOutcome) -> TerminalOutcome {
        TerminalOutcome {
            generation: outcome.generation,
            card_cleared: outcome.card_cleared,
            interrupt: self.take_interrupt(state, outcome.interrupt),
        }
    }

    fn clear_terminal(&self, state: &mut State) -> TerminalOutcome {
        let outcome = state.clear_work();
        self.terminal_outcome(state, outcome)
    }

    /// Shared terminal reset for Stop and app quit: cancels active work,
    /// resolves any owed remote interrupt, and forgets the meeting and
    /// session.
    fn reset_work(&self, state: &mut State) -> TerminalOutcome {
        let outcome = self.clear_terminal(state);
        state.session = None;
        state.meeting_id = None;
        state.pending_interrupt = None;
        outcome
    }

    fn notify_terminal(&self, outcome: &TerminalOutcome) {
        if outcome.card_cleared {
            self.notify(outcome.generation, None);
        }
    }

    /// Finishes a terminal cancellation after releasing the state lock:
    /// clears the card callback when it was showing and spawns any resolved
    /// remote interrupt. Returns the new generation.
    fn finish_terminal(self: &Arc<Self>, outcome: TerminalOutcome, notify: bool) -> u64 {
        if notify {
            self.notify_terminal(&outcome);
        }
        let generation = outcome.generation;
        if let Some(target) = outcome.interrupt {
            self.spawn_interrupt(target);
        }
        generation
    }

    fn start_locked(
        &self,
        state: &mut State,
        meeting_id: &str,
        entries: &[TranscriptEntry],
        metadata: &MeetingMetadata,
        question: Option<&str>,
    ) -> (RequestPlan, CardUpdate) {
        let _ = state.cancel_active();
        let generation = state.generation;
        let explicit = normalized_question(question).map(str::to_owned);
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
        (
            RequestPlan {
                identity: RequestIdentity {
                    generation,
                    meeting_id: meeting_id.to_owned(),
                },
                request,
                deadline: Deadline::after(REQUEST_TIMEOUT),
                prompt,
                title,
            },
            CardUpdate {
                generation,
                card: Some(card),
            },
        )
    }

    fn launch(self: &Arc<Self>, plan: RequestPlan) {
        lifecycle::register_active(&plan.request);
        let inner = Arc::clone(self);
        let _ = std::thread::Builder::new()
            .name("hex-meeting-research".into())
            .spawn(move || run_request(inner, plan));
    }

    fn observe(
        self: &Arc<Self>,
        meeting_id: &str,
        entries: Arc<[TranscriptEntry]>,
        metadata: &MeetingMetadata,
        phrase: &str,
        now: Instant,
    ) -> bool {
        if self.halted.load(Ordering::Acquire) {
            return false;
        }
        let mut terminal = None;
        let plan = {
            let mut state = self.lock();
            if !lab_enabled() {
                terminal = Some(self.clear_terminal(&mut state));
                None
            } else {
                if state.meeting_id.as_deref() != Some(meeting_id) {
                    terminal = Some(self.clear_terminal(&mut state));
                    state.meeting_id = Some(meeting_id.to_owned());
                    state.session = None;
                    state.pending_interrupt = None;
                }
                state.latest_entries = Arc::clone(&entries);
                state.latest_metadata = metadata.clone();
                let trigger = state.detector.observe(&entries, phrase, now);
                trigger.map(|trigger| {
                    self.start_locked(
                        &mut state,
                        meeting_id,
                        &entries,
                        metadata,
                        trigger.question.as_deref(),
                    )
                })
            }
        };
        if let Some(outcome) = terminal {
            self.finish_terminal(outcome, true);
        }
        let Some((plan, update)) = plan else {
            return false;
        };
        self.notify(update.generation, update.card);
        self.launch(plan);
        true
    }

    /// Starts an inferred-question request from a global shortcut against the
    /// latest observed transcript and metadata, sharing this recording's
    /// session and superseding any in-flight request.
    fn trigger_from_shortcut(self: &Arc<Self>) -> bool {
        if self.halted.load(Ordering::Acquire) || !lab_enabled() {
            return false;
        }
        let started = {
            let mut state = self.lock();
            let Some(meeting_id) = state.meeting_id.clone() else {
                return false;
            };
            let entries = Arc::clone(&state.latest_entries);
            let metadata = state.latest_metadata.clone();
            Some(self.start_locked(&mut state, &meeting_id, &entries, &metadata, None))
        };
        let Some((plan, update)) = started else {
            return false;
        };
        self.notify(update.generation, update.card);
        self.launch(plan);
        true
    }

    fn dismiss(self: &Arc<Self>) -> u64 {
        self.terminate(false, |inner, state| {
            let outcome = state.dismiss_work();
            inner.terminal_outcome(state, outcome)
        })
    }

    fn stop(self: &Arc<Self>) {
        self.terminate(false, |inner, state| inner.reset_work(state));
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
        let phrase = crate::app_settings::meeting_research_phrase();
        self.observe_with_phrase(meeting_id, entries, metadata, &phrase, now)
    }

    /// Observes with `phrase` in place of the saved setting; invalid or empty
    /// phrases fall back to [`DEFAULT_PHRASE`].
    fn observe_with_phrase(
        &self,
        meeting_id: &str,
        entries: &[TranscriptEntry],
        metadata: &MeetingMetadata,
        phrase: &str,
        now: Instant,
    ) -> bool {
        self.inner
            .observe(meeting_id, Arc::from(entries), metadata, phrase, now)
    }

    /// Observes a transcript slice already shared with the recording capsule's
    /// reader, avoiding a copy of the live transcript on every tick.
    pub(crate) fn observe_shared(
        &self,
        meeting_id: &str,
        entries: Arc<[TranscriptEntry]>,
        metadata: &MeetingMetadata,
        now: Instant,
    ) -> bool {
        let phrase = crate::app_settings::meeting_research_phrase();
        self.inner
            .observe(meeting_id, entries, metadata, &phrase, now)
    }

    /// Starts an inferred-question request from the global research shortcut,
    /// reusing this meeting's research session and superseding any in-flight
    /// request. No-op until the controller has observed this recording.
    pub fn trigger_from_shortcut(&self) -> bool {
        self.inner.trigger_from_shortcut()
    }

    /// Makes this recording's controller the target of the global research
    /// shortcut while it is recording with the lab on.
    pub(crate) fn activate_shortcut(&self) {
        lifecycle::set_shortcut_target(&self.inner);
    }

    /// Clears this controller as the shortcut target if it still is.
    pub(crate) fn deactivate_shortcut(&self) {
        lifecycle::clear_shortcut_target(&self.inner);
    }

    /// Closes the card from the capsule's Close button: cancels any in-flight
    /// request without touching the UI thread, discards the card, keeps the
    /// meeting's research session for a later trigger, and returns the new
    /// generation so late callbacks can be rejected. The caller clears its
    /// local card; this deliberately does not invoke the card callback.
    pub fn dismiss(&self) -> u64 {
        self.inner.dismiss()
    }

    /// Stops work and clears state without invoking the card callback.
    #[cfg(test)]
    fn stop(&self) {
        self.inner.stop();
    }

    /// Stops this recording's controller for good: no later observation can
    /// trigger again, even if a tick races the stop event.
    pub fn halt(&self) {
        lifecycle::clear_shortcut_target(&self.inner);
        self.inner.halt();
    }

    /// Turns matching off while keeping the meeting's research session: cancels
    /// in-flight work, invalidates late results, clears the card, and resets
    /// the detector so re-enabling never replays old speech.
    pub fn lab_off(&self) {
        lifecycle::clear_shortcut_target(&self.inner);
        self.inner.lab_off_now();
    }
}

/// Handles the global research shortcut: only an active recording whose lab
/// is on and whose controller has observed the meeting can be triggered, and
/// nothing here touches Hex's window or focus.
pub fn trigger_from_shortcut() -> bool {
    if !lab_enabled() {
        return false;
    }
    let Some(inner) = lifecycle::active_shortcut_controller() else {
        return false;
    };
    inner.trigger_from_shortcut()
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
            if !plan.identity.is_current(&state) {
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
                    if !plan.identity.is_current(&state) || context.stopped() {
                        return;
                    }
                    session
                }
                Err(failure) => {
                    let should_finish = {
                        let state = inner.lock();
                        plan.identity.is_current(&state) && !context.stopped()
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
        if !plan.identity.is_current(state) || context.stopped() {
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
