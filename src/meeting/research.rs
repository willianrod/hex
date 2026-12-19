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
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant};

use super::{MeetingManifest, Speakers, TranscriptEntry};

mod context;
mod detector;
pub mod opencode;

#[cfg(test)]
static TEST_LAB: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// Whether Labs › Meeting research is on at the point work starts.
pub(crate) fn lab_enabled() -> bool {
    #[cfg(test)]
    if TEST_LAB.load(Ordering::Acquire) > 0 {
        return true;
    }
    crate::labs::meeting_research()
}

#[cfg(test)]
pub(crate) fn set_test_lab(on: bool) {
    if on {
        TEST_LAB.fetch_add(1, Ordering::AcqRel);
    } else {
        TEST_LAB.fetch_sub(1, Ordering::AcqRel);
    }
}

#[cfg(test)]
pub(crate) struct LabGuard;

#[cfg(test)]
impl LabGuard {
    pub(crate) fn enable() -> Self {
        set_test_lab(true);
        Self
    }
}

#[cfg(test)]
impl Drop for LabGuard {
    fn drop(&mut self) {
        set_test_lab(false);
    }
}

#[cfg(test)]
pub use context::trigger_in_text;
pub use context::{DEFAULT_PHRASE, build_prompt, load_metadata};
pub use detector::Detector;

/// Minimum wait before a repeated microphone recognition of the phrase can
/// start another research request.
pub const TRIGGER_COOLDOWN: Duration = Duration::from_secs(3);

/// Overall deadline for one research request (session creation plus agent
/// answer).
pub const REQUEST_TIMEOUT: Duration = Duration::from_secs(120);

/// Best-effort remote interrupt wait when Hex quits.
const QUIT_INTERRUPT_BUDGET: Duration = Duration::from_secs(2);

/// One absolute deadline shared by every stage of a research request.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Deadline {
    at: Instant,
}

impl Deadline {
    pub fn after(timeout: Duration) -> Self {
        Self {
            at: Instant::now() + timeout,
        }
    }

    pub fn remaining(self) -> Duration {
        self.at.saturating_duration_since(Instant::now())
    }

    pub fn expired(self) -> bool {
        self.remaining().is_zero()
    }

    pub(super) fn capped(self, budget: Duration) -> Self {
        Self {
            at: self.at.min(Instant::now() + budget),
        }
    }
}

/// Whether a research request at this cancel token must stop now.
pub(super) fn cancelled(cancel: &AtomicBool) -> bool {
    cancel.load(Ordering::Acquire) || !lab_enabled() || crate::desktop::process_exit::quitting()
}

/// A friendly failure class the card renders in the interface language.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Failure {
    NotRunning,
    Outdated,
    SessionFailed,
    RequestFailed,
    WorkspaceUnavailable,
    ModelFailed,
    EmptyAnswer,
    TimedOut,
    SessionLost,
    Cancelled,
}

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

impl Card {
    fn working(question: Option<String>) -> Self {
        Self {
            question,
            status: CardStatus::Working,
        }
    }
}

/// Metadata sent with a research request; absent calendar or app details are
/// simply omitted from the prompt.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct MeetingMetadata {
    pub title: String,
    pub app: Option<String>,
    pub calendar_title: Option<String>,
    pub attendees: Vec<String>,
    pub transcript_language: Option<String>,
    pub speakers: Speakers,
}

impl MeetingMetadata {
    pub fn from_manifest(manifest: &MeetingManifest) -> Self {
        let calendar = manifest.calendar.as_ref();
        Self {
            title: crate::meeting::display_title(manifest),
            app: manifest.app.clone(),
            calendar_title: calendar.map(|calendar| calendar.title.clone()),
            attendees: calendar
                .map(|calendar| calendar.attendees.clone())
                .unwrap_or_default(),
            transcript_language: manifest.transcript_language.clone(),
            speakers: manifest.speakers.clone(),
        }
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
        deadline: Deadline,
        cancelled: &AtomicBool,
    ) -> Result<String, Failure>;

    fn ask(
        &self,
        session: &str,
        prompt: &str,
        deadline: Deadline,
        cancelled: &AtomicBool,
    ) -> Result<String, Failure>;

    fn interrupt(&self, session: &str);
}

struct ActiveRequest {
    agent: Arc<dyn Agent>,
    cancel: AtomicBool,
    session: Mutex<Option<String>>,
}

impl ActiveRequest {
    fn session(&self) -> Option<String> {
        self.session
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }

    fn set_session(&self, session: &str) {
        *self
            .session
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(session.to_owned());
    }
}

#[derive(Default)]
struct State {
    meeting_id: Option<String>,
    detector: Detector,
    session: Option<String>,
    active: Option<Arc<ActiveRequest>>,
    card: Option<Card>,
    generation: u64,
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
}

static CONTROLLERS: Mutex<Vec<Weak<ControllerInner>>> = Mutex::new(Vec::new());

fn register_controller(inner: &Arc<ControllerInner>) {
    let mut registry = CONTROLLERS
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    registry.retain(|weak| weak.strong_count() > 0);
    registry.push(Arc::downgrade(inner));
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

    /// Cancels and forgets the active request, invalidating any late result.
    /// Returns the remote session to interrupt when one may be running.
    fn cancel_active(state: &mut State) -> Option<(Arc<dyn Agent>, String)> {
        state.generation = state.generation.wrapping_add(1);
        let active = state.active.take()?;
        active.cancel.store(true, Ordering::Release);
        active
            .session()
            .map(|session| (Arc::clone(&active.agent), session))
    }

    fn finish(
        &self,
        generation: u64,
        meeting_id: &str,
        session: &str,
        result: Result<&str, Failure>,
    ) {
        let (notify, interrupt) = {
            let mut state = self.lock();
            if state.generation != generation || state.meeting_id.as_deref() != Some(meeting_id) {
                return;
            }
            state.active = None;
            let explicit = state.card.as_ref().and_then(|card| card.question.clone());
            let mut interrupt = None;
            let card = match result {
                Ok(raw) => {
                    let mut card = state
                        .card
                        .clone()
                        .unwrap_or_else(|| Card::working(explicit.clone()));
                    let _ = context::apply_reply(&mut card, explicit.as_deref(), raw)
                        .map_err(|failure| card.status = CardStatus::Failed(failure));
                    card
                }
                Err(failure) => {
                    if failure == Failure::SessionLost && state.session.as_deref() == Some(session)
                    {
                        state.session = None;
                    }
                    if failure == Failure::TimedOut && state.session.as_deref() == Some(session) {
                        state.session = None;
                        if !session.is_empty() {
                            interrupt = Some((Arc::clone(&self.agent), session.to_owned()));
                        }
                    }
                    let mut card = state
                        .card
                        .clone()
                        .unwrap_or_else(|| Card::working(explicit));
                    card.status = CardStatus::Failed(failure);
                    card
                }
            };
            state.card = Some(card.clone());
            (Some(card), interrupt)
        };
        if let Some((agent, session)) = interrupt {
            interrupt_async(agent, session);
        }
        if let Some(card) = notify {
            self.notify(generation, Some(card));
        }
    }

    /// Turns matching off immediately: cancels in-flight work, clears the
    /// card, and resets the detector so re-enabling never replays old speech.
    /// Returns the remote session to interrupt when one may be running.
    fn lab_off_now(&self) -> Option<(Arc<dyn Agent>, String)> {
        let (generation, cleared, interrupt) = {
            let mut state = self.lock();
            state.detector.reset();
            let interrupt = ControllerInner::cancel_active(&mut state);
            let generation = state.generation;
            let cleared = state.card.take().is_some();
            (generation, cleared, interrupt)
        };
        if cleared {
            self.notify(generation, None);
        }
        interrupt
    }
}

struct Plan {
    generation: u64,
    meeting_id: String,
    request: Arc<ActiveRequest>,
    deadline: Deadline,
    prompt: String,
    title: String,
    card: Card,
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
        });
        register_controller(&inner);
        Self { inner }
    }

    /// The controller's current card-update generation.
    pub fn generation(&self) -> u64 {
        self.inner.lock().generation
    }

    /// Records the current transcript edge without triggering.
    pub fn prime(&self, meeting_id: &str, entries: &[TranscriptEntry]) {
        let mut state = self.inner.lock();
        state.meeting_id = Some(meeting_id.to_owned());
        state.detector.prime(meeting_id, entries);
    }

    /// Observes the live transcript. Returns true when a new research request
    /// started. While `lab_on` is false nothing is matched, any active request
    /// is cancelled, the card clears, and the detector resets so re-enabling
    /// never replays old speech.
    pub fn observe(
        &self,
        meeting_id: &str,
        entries: &[TranscriptEntry],
        metadata: &MeetingMetadata,
        lab_on: bool,
        now: Instant,
    ) -> bool {
        if self.inner.halted.load(Ordering::Acquire) {
            return false;
        }
        let lab_on = lab_on && lab_enabled();
        let mut interrupt: Option<(Arc<dyn Agent>, String)> = None;
        let mut clear = None;
        let mut working_update = None;
        let mut previous_session = None;
        let plan = {
            let mut state = self.inner.lock();
            if !lab_on {
                state.detector.reset();
                interrupt = ControllerInner::cancel_active(&mut state);
                let generation = state.generation;
                if state.card.take().is_some() {
                    clear = Some(generation);
                }
                None
            } else {
                if state.meeting_id.as_deref() != Some(meeting_id) {
                    interrupt = ControllerInner::cancel_active(&mut state);
                    state.meeting_id = Some(meeting_id.to_owned());
                    state.session = None;
                    state.detector.reset();
                    let generation = state.generation;
                    if state.card.take().is_some() {
                        clear = Some(generation);
                    }
                }
                let trigger = state
                    .detector
                    .observe(meeting_id, entries, DEFAULT_PHRASE, now);
                trigger.map(|trigger| {
                    if let Some(active) = state.active.take() {
                        active.cancel.store(true, Ordering::Release);
                        previous_session = active.session().or_else(|| state.session.clone());
                    }
                    state.generation = state.generation.wrapping_add(1);
                    let generation = state.generation;
                    let explicit = trigger
                        .question
                        .as_deref()
                        .map(str::trim)
                        .filter(|question| !question.is_empty())
                        .map(str::to_owned);
                    let card = Card::working(explicit.clone());
                    let prompt = build_prompt(metadata, entries, explicit.as_deref());
                    let title = research_title(&metadata.title);
                    let request = Arc::new(ActiveRequest {
                        agent: Arc::clone(&self.inner.agent),
                        cancel: AtomicBool::new(false),
                        session: Mutex::new(state.session.clone()),
                    });
                    state.active = Some(Arc::clone(&request));
                    state.card = Some(card.clone());
                    working_update = Some(CardUpdate {
                        generation,
                        card: Some(card.clone()),
                    });
                    Plan {
                        generation,
                        meeting_id: meeting_id.to_owned(),
                        request,
                        deadline: Deadline::after(REQUEST_TIMEOUT),
                        prompt,
                        title,
                        card,
                    }
                })
            }
        };
        if let Some((agent, session)) = interrupt {
            interrupt_async(agent, session);
        }
        if let Some(generation) = clear {
            self.inner.notify(generation, None);
        }
        let Some(plan) = plan else {
            return false;
        };
        if let Some(update) = working_update {
            self.inner.notify(update.generation, update.card);
        }
        register_active(&plan.request);
        let inner = Arc::clone(&self.inner);
        let interrupt_session = previous_session;
        let _ = std::thread::Builder::new()
            .name("hex-meeting-research".into())
            .spawn(move || run_request(inner, plan, interrupt_session));
        true
    }

    /// Closes the card from the capsule's Close button: cancels any in-flight
    /// request without touching the UI thread, discards the card, keeps the
    /// meeting's research session for a later trigger, and returns the new
    /// generation so late callbacks can be rejected. The caller clears its
    /// local card; this deliberately does not invoke the card callback.
    pub fn dismiss(&self) -> u64 {
        let (generation, interrupt) = {
            let mut state = self.inner.lock();
            state.card = None;
            let interrupt = ControllerInner::cancel_active(&mut state);
            (state.generation, interrupt)
        };
        if let Some((agent, session)) = interrupt {
            interrupt_async(agent, session);
        }
        generation
    }

    /// Stops work and clears state without invoking the card callback, for a
    /// capsule event handler that clears its own local card.
    pub fn stop(&self) {
        let interrupt = {
            let mut state = self.inner.lock();
            let interrupt = ControllerInner::cancel_active(&mut state);
            state.card = None;
            state.detector.reset();
            state.session = None;
            state.meeting_id = None;
            interrupt
        };
        if let Some((agent, session)) = interrupt {
            interrupt_async(agent, session);
        }
    }

    /// Stops this recording's controller for good: no later observation can
    /// trigger again, even if a tick races the stop event.
    pub fn halt(&self) {
        self.inner.halted.store(true, Ordering::Release);
        self.stop();
    }

    /// Turns matching off while keeping the meeting's research session: cancels
    /// in-flight work, invalidates late results, clears the card, and resets
    /// the detector so re-enabling never replays old speech.
    pub fn lab_off(&self) {
        if let Some((agent, session)) = self.inner.lab_off_now() {
            interrupt_async(agent, session);
        }
    }
}

fn interrupt_async(agent: Arc<dyn Agent>, session: String) {
    let _ = std::thread::Builder::new()
        .name("hex-meeting-research-interrupt".into())
        .spawn(move || agent.interrupt(&session));
}

fn research_title(meeting_title: &str) -> String {
    let title = meeting_title.trim();
    if title.is_empty() {
        "Hex research".to_owned()
    } else {
        format!("Hex research · {title}")
    }
}

fn run_request(inner: Arc<ControllerInner>, plan: Plan, interrupt_session: Option<String>) {
    if let Some(session) = interrupt_session {
        inner.agent.interrupt(&session);
    }
    if cancelled(&plan.request.cancel) {
        return;
    }
    let session = {
        let _creating = inner
            .session_create
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let existing = {
            let state = inner.lock();
            if state.generation != plan.generation
                || state.meeting_id.as_deref() != Some(&plan.meeting_id)
            {
                return;
            }
            state.session.clone()
        };
        match existing {
            Some(session) => session,
            None => {
                match inner
                    .agent
                    .create_session(&plan.title, plan.deadline, &plan.request.cancel)
                {
                    Ok(session) => {
                        let mut state = inner.lock();
                        if state.meeting_id.as_deref() == Some(&plan.meeting_id)
                            && state.session.is_none()
                        {
                            state.session = Some(session.clone());
                        }
                        if state.generation != plan.generation
                            || state.meeting_id.as_deref() != Some(&plan.meeting_id)
                            || cancelled(&plan.request.cancel)
                        {
                            return;
                        }
                        session
                    }
                    Err(failure) => {
                        let should_finish = {
                            let state = inner.lock();
                            state.generation == plan.generation
                                && state.meeting_id.as_deref() == Some(&plan.meeting_id)
                                && !cancelled(&plan.request.cancel)
                        };
                        if should_finish {
                            inner.finish(plan.generation, &plan.meeting_id, "", Err(failure));
                        }
                        return;
                    }
                }
            }
        }
    };
    if cancelled(&plan.request.cancel) {
        return;
    }
    plan.request.set_session(&session);
    if plan.deadline.expired() {
        inner.finish(
            plan.generation,
            &plan.meeting_id,
            &session,
            Err(Failure::TimedOut),
        );
        return;
    }
    let result = inner
        .agent
        .ask(&session, &plan.prompt, plan.deadline, &plan.request.cancel);
    if cancelled(&plan.request.cancel) {
        return;
    }
    match result {
        Ok(reply) => inner.finish(plan.generation, &plan.meeting_id, &session, Ok(&reply)),
        Err(failure) => inner.finish(plan.generation, &plan.meeting_id, &session, Err(failure)),
    }
}

static ACTIVE: Mutex<Vec<Weak<ActiveRequest>>> = Mutex::new(Vec::new());

fn register_active(active: &Arc<ActiveRequest>) {
    let mut registry = ACTIVE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    registry.retain(|weak| weak.strong_count() > 0);
    registry.push(Arc::downgrade(active));
}

fn cancel_active_tokens() {
    let mut registry = ACTIVE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    registry.retain(|weak| {
        if let Some(active) = weak.upgrade() {
            active.cancel.store(true, Ordering::Release);
            true
        } else {
            false
        }
    });
}

fn active_interrupts() -> Vec<(Arc<dyn Agent>, String)> {
    let mut registry = ACTIVE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let mut targets = Vec::new();
    for weak in std::mem::take(&mut *registry) {
        if let Some(active) = weak.upgrade() {
            active.cancel.store(true, Ordering::Release);
            if let Some(session) = active.session() {
                targets.push((Arc::clone(&active.agent), session));
            }
        }
    }
    targets
}

/// Keeps in-flight research in step with Labs › Meeting research: turning it
/// off immediately cancels active requests, interrupts their remote sessions,
/// clears their cards, and resets detector state so re-enabling never replays
/// speech heard while off.
pub(crate) fn reconcile_lab(on: bool) {
    if on {
        return;
    }
    cancel_active_tokens();
    let controllers: Vec<Arc<ControllerInner>> = {
        let mut registry = CONTROLLERS
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        registry.retain(|weak| weak.strong_count() > 0);
        registry.iter().filter_map(Weak::upgrade).collect()
    };
    let mut interrupts = Vec::new();
    for controller in controllers {
        if let Some(target) = controller.lab_off_now() {
            interrupts.push(target);
        }
    }
    for (agent, session) in interrupts {
        interrupt_async(agent, session);
    }
}

/// Cancels every in-flight research request for app quit and makes a bounded
/// best-effort remote interrupt of any active session.
pub(crate) fn cancel_all() {
    let targets = active_interrupts();
    if targets.is_empty() {
        return;
    }
    let (sender, receiver) = std::sync::mpsc::channel();
    let mut pending = 0usize;
    for (agent, session) in targets {
        let sender = sender.clone();
        let spawned = std::thread::Builder::new()
            .name("hex-meeting-research-quit-interrupt".into())
            .spawn(move || {
                agent.interrupt(&session);
                let _ = sender.send(());
            });
        if spawned.is_ok() {
            pending += 1;
        }
    }
    drop(sender);
    let deadline = Instant::now() + QUIT_INTERRUPT_BUDGET;
    while pending > 0 {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() || receiver.recv_timeout(left).is_err() {
            break;
        }
        pending -= 1;
    }
}

#[cfg(test)]
#[path = "research/tests.rs"]
mod tests;
