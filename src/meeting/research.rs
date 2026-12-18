//! Labs › Meeting research: a spoken phrase heard on the microphone starts
//! one read-only research request in a per-meeting OpenCode session and shows
//! the answer on a research card beside the recording capsule.
//!
//! The detector is deterministic: it scans only newly appended microphone
//! entries, matches the phrase on word boundaries ignoring case and
//! punctuation, applies a cooldown, and treats trailing words in the same
//! utterance as the explicit question. The controller owns the per-meeting
//! session, cancels any in-flight request when a new trigger replaces it, and
//! clears the card on close, meeting stop, lab off, and quit. Nothing here
//! logs transcript text, questions, answers, or source links.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use super::{MeetingManifest, MeetingSource, Speakers, TranscriptEntry};

mod context;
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

pub use context::{DEFAULT_PHRASE, build_prompt, trigger_in_text};

/// Minimum wait before a repeated microphone recognition of the phrase can
/// start another research request.
pub const TRIGGER_COOLDOWN: Duration = Duration::from_secs(3);

/// Overall deadline for one research request (session creation plus agent
/// answer).
pub const REQUEST_TIMEOUT: Duration = Duration::from_secs(120);

/// A friendly failure class the card renders in the interface language.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Failure {
    NotRunning,
    Outdated,
    SessionFailed,
    WorkspaceUnavailable,
    ModelFailed,
    EmptyAnswer,
    TimedOut,
    SessionLost,
    Cancelled,
}

impl Failure {
    pub const fn label(self) -> &'static str {
        match self {
            Self::NotRunning => "OpenCode isn't running",
            Self::Outdated => "Update OpenCode 2 to use meeting research",
            Self::SessionFailed => "Couldn't start the research session",
            Self::WorkspaceUnavailable => "The research workspace isn't available",
            Self::ModelFailed => "The research model couldn't answer",
            Self::EmptyAnswer => "The research agent returned no answer",
            Self::TimedOut => "Research took too long and stopped",
            Self::SessionLost => "The research session disappeared",
            Self::Cancelled => "Research was cancelled",
        }
    }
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

fn manifest_metadata(meeting_id: &str) -> Option<MeetingMetadata> {
    if meeting_id.is_empty() || meeting_id.contains('/') || meeting_id.contains('\\') {
        return None;
    }
    let root = crate::meeting::root().ok()?;
    context::metadata_from_manifest_file(&root.join(meeting_id).join("manifest.json"))
}

/// A detected research trigger: the explicit trailing question when one was
/// spoken in the same utterance.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Trigger {
    pub question: Option<String>,
}

/// Deterministic microphone transcript matcher for the spoken trigger
/// phrase. It only evaluates newly appended microphone entries and never
/// re-reads old lines after a reset.
pub struct Detector {
    meeting_id: Option<String>,
    cursor_end_ms: u64,
    cursor_tail: String,
    initialized: bool,
    last_fired: Option<(String, Instant)>,
}

impl Default for Detector {
    fn default() -> Self {
        Self::new()
    }
}

impl Detector {
    pub fn new() -> Self {
        Self {
            meeting_id: None,
            cursor_end_ms: 0,
            cursor_tail: String::new(),
            initialized: false,
            last_fired: None,
        }
    }

    pub fn reset(&mut self) {
        *self = Self::new();
    }

    /// Records the current transcript edge without matching it, so attaching
    /// mid-meeting or turning the lab on never replays old speech.
    pub fn prime(&mut self, meeting_id: &str, entries: &[TranscriptEntry]) {
        self.reset();
        self.meeting_id = Some(meeting_id.to_owned());
        self.advance(entries);
        self.initialized = true;
    }

    /// Observes `entries` at `now`; returns one trigger for newly appended
    /// microphone speech, respecting the cooldown.
    pub fn observe(
        &mut self,
        meeting_id: &str,
        entries: &[TranscriptEntry],
        phrase: &str,
        now: Instant,
    ) -> Option<Trigger> {
        if self.meeting_id.as_deref() != Some(meeting_id) {
            self.prime(meeting_id, entries);
            return None;
        }
        if !self.initialized {
            self.advance(entries);
            self.initialized = true;
            return None;
        }
        let previous_end = self.cursor_end_ms;
        let previous_tail = self.cursor_tail.clone();
        let fresh: Vec<&TranscriptEntry> = entries
            .iter()
            .filter(|entry| {
                entry.source == MeetingSource::Microphone
                    && (entry.end_ms > previous_end
                        || (entry.end_ms == previous_end
                            && previous_end > 0
                            && entry.text != previous_tail))
            })
            .collect();
        self.advance(entries);
        for entry in fresh {
            let Some(question) = trigger_in_text(&entry.text, phrase) else {
                continue;
            };
            let key = crate::dictation::voice_prompt::words(&entry.text)
                .into_iter()
                .map(|word| word.key)
                .collect::<Vec<_>>()
                .join(" ");
            if self.last_fired.as_ref().is_some_and(|(last_key, last)| {
                *last_key == key && now.saturating_duration_since(*last) < TRIGGER_COOLDOWN
            }) {
                continue;
            }
            self.last_fired = Some((key, now));
            return Some(Trigger { question });
        }
        None
    }

    fn advance(&mut self, entries: &[TranscriptEntry]) {
        if let Some(last) = entries
            .iter()
            .rev()
            .find(|entry| entry.source == MeetingSource::Microphone)
            && last.end_ms >= self.cursor_end_ms
        {
            self.cursor_end_ms = last.end_ms;
            self.cursor_tail.clone_from(&last.text);
        }
    }
}

/// The agent port the controller drives: one per-meeting OpenCode session,
/// one prompt at a time, interrupted when replaced or closed.
pub trait Agent: Send + Sync {
    fn create_session(
        &self,
        title: &str,
        workspace: Option<&Path>,
        cancelled: &AtomicBool,
    ) -> Result<String, Failure>;

    fn ask(
        &self,
        session: &str,
        prompt: &str,
        timeout: Duration,
        cancelled: &AtomicBool,
    ) -> Result<String, Failure>;

    fn interrupt(&self, session: &str);
}

struct Active {
    generation: u64,
    cancel: Arc<AtomicBool>,
}

#[derive(Default)]
struct State {
    meeting_id: Option<String>,
    detector: Detector,
    phrase: String,
    session: Option<String>,
    active: Option<Active>,
    card: Option<Card>,
    generation: u64,
    workspace: Option<PathBuf>,
}

struct ControllerInner {
    agent: Arc<dyn Agent>,
    on_card: Arc<dyn Fn(Option<Card>) + Send + Sync>,
    state: Mutex<State>,
    /// Serializes lazy session creation so concurrent triggers for one
    /// meeting still reuse a single research session.
    session_create: Mutex<()>,
}

impl ControllerInner {
    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn notify(&self, card: Option<Card>) {
        (self.on_card)(card);
    }

    fn finish(&self, generation: u64, session: &str, result: Result<&str, Failure>) {
        let notify = {
            let mut state = self.lock();
            if state.generation != generation {
                return;
            }
            state.active = None;
            let explicit = state.card.as_ref().and_then(|card| card.question.clone());
            match result {
                Ok(raw) => {
                    let mut card = state
                        .card
                        .clone()
                        .unwrap_or_else(|| Card::working(explicit.clone()));
                    let _ = context::apply_reply(&mut card, explicit.as_deref(), raw)
                        .map_err(|failure| card.status = CardStatus::Failed(failure));
                    state.card = Some(card.clone());
                    Some(Some(card))
                }
                Err(failure) => {
                    if failure == Failure::SessionLost && state.session.as_deref() == Some(session)
                    {
                        state.session = None;
                    }
                    let mut card = state
                        .card
                        .clone()
                        .unwrap_or_else(|| Card::working(explicit));
                    card.status = CardStatus::Failed(failure);
                    state.card = Some(card.clone());
                    Some(Some(card))
                }
            }
        };
        if let Some(card) = notify {
            self.notify(card);
        }
    }
}

struct Plan {
    generation: u64,
    meeting_id: String,
    cancel: Arc<AtomicBool>,
    prompt: String,
    title: String,
    previous_session: Option<String>,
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
    pub fn new(agent: Arc<dyn Agent>, on_card: Arc<dyn Fn(Option<Card>) + Send + Sync>) -> Self {
        Self {
            inner: Arc::new(ControllerInner {
                agent,
                on_card,
                state: Mutex::new(State {
                    phrase: DEFAULT_PHRASE.to_owned(),
                    ..State::default()
                }),
                session_create: Mutex::new(()),
            }),
        }
    }

    /// Sets the trigger phrase for subsequent observations.
    pub fn set_phrase(&self, phrase: &str) {
        self.inner.lock().phrase = phrase.to_owned();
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
        let mut silent_old: Option<(Arc<AtomicBool>, Option<String>)> = None;
        let mut notify_clear = false;
        let plan = {
            let mut state = self.inner.lock();
            if !lab_on {
                state.detector.reset();
                if let Some(active) = state.active.take() {
                    active.cancel.store(true, Ordering::Release);
                    silent_old = Some((active.cancel, state.session.clone()));
                }
                if state.card.take().is_some() {
                    notify_clear = true;
                }
                None
            } else {
                if state.meeting_id.as_deref() != Some(meeting_id) {
                    if let Some(active) = state.active.take() {
                        active.cancel.store(true, Ordering::Release);
                        silent_old = Some((active.cancel, state.session.clone()));
                    }
                    state.meeting_id = Some(meeting_id.to_owned());
                    state.session = None;
                    state.detector.reset();
                    if state.card.take().is_some() {
                        notify_clear = true;
                    }
                }
                let phrase = state.phrase.clone();
                let trigger = state.detector.observe(meeting_id, entries, &phrase, now);
                trigger.map(|trigger| {
                    let previous_session = state.active.take().and_then(|active| {
                        active.cancel.store(true, Ordering::Release);
                        state.session.clone()
                    });
                    state.generation = state.generation.wrapping_add(1);
                    let generation = state.generation;
                    let cancel = Arc::new(AtomicBool::new(false));
                    let explicit = trigger
                        .question
                        .as_deref()
                        .map(str::trim)
                        .filter(|question| !question.is_empty())
                        .map(str::to_owned);
                    let card = Card::working(explicit.clone());
                    let prompt = build_prompt(metadata, entries, explicit.as_deref());
                    let title = research_title(&metadata.title);
                    state.active = Some(Active {
                        generation,
                        cancel: Arc::clone(&cancel),
                    });
                    state.card = Some(card.clone());
                    Plan {
                        generation,
                        meeting_id: meeting_id.to_owned(),
                        cancel,
                        prompt,
                        title,
                        previous_session,
                        card,
                    }
                })
            }
        };
        if let Some((cancel, session)) = silent_old {
            cancel.store(true, Ordering::Release);
            if let Some(session) = session {
                self.interrupt_async(session);
            }
        }
        if notify_clear {
            self.inner.notify(None);
        }
        let Some(plan) = plan else {
            return false;
        };
        self.inner.notify(Some(plan.card.clone()));
        register_cancel(&plan.cancel);
        let interrupt_session = plan.previous_session.clone();
        let inner = Arc::clone(&self.inner);
        let _ = std::thread::Builder::new()
            .name("hex-meeting-research".into())
            .spawn(move || run_request(inner, plan, interrupt_session));
        true
    }

    /// Closes the card from the capsule's Close button: cancels any in-flight
    /// request without touching the UI thread, discards the card, and keeps
    /// the meeting's research session for a later trigger. The caller clears
    /// its local card; this deliberately does not invoke the card callback.
    pub fn dismiss(&self) {
        let session = {
            let mut state = self.inner.lock();
            state.card = None;
            state.generation = state.generation.wrapping_add(1);
            let Some(active) = state.active.take() else {
                return;
            };
            active.cancel.store(true, Ordering::Release);
            state.session.clone()
        };
        if let Some(session) = session {
            self.interrupt_async(session);
        }
    }

    /// Stops work and clears state without invoking the card callback, for a
    /// capsule event handler that clears its own local card.
    pub fn stop(&self) {
        let session = {
            let mut state = self.inner.lock();
            state.generation = state.generation.wrapping_add(1);
            let active = state.active.take();
            let had_active = active.is_some();
            if let Some(active) = active {
                active.cancel.store(true, Ordering::Release);
            }
            state.card = None;
            state.detector.reset();
            let session = state.session.take();
            state.meeting_id = None;
            had_active.then_some(session).flatten()
        };
        if let Some(session) = session {
            self.interrupt_async(session);
        }
    }

    fn interrupt_async(&self, session: String) {
        let agent = Arc::clone(&self.inner.agent);
        let _ = std::thread::Builder::new()
            .name("hex-meeting-research-interrupt".into())
            .spawn(move || agent.interrupt(&session));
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

fn run_request(inner: Arc<ControllerInner>, plan: Plan, interrupt_session: Option<String>) {
    let cancelled = |cancel: &AtomicBool| {
        cancel.load(Ordering::Acquire) || !lab_enabled() || crate::desktop::process_exit::quitting()
    };
    if let Some(session) = interrupt_session {
        inner.agent.interrupt(&session);
    }
    if cancelled(&plan.cancel) {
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
                && state.meeting_id.as_deref() != Some(&plan.meeting_id)
            {
                return;
            }
            state.session.clone()
        };
        match existing {
            Some(session) => session,
            None => {
                let workspace = inner.lock().workspace.clone();
                match inner
                    .agent
                    .create_session(&plan.title, workspace.as_deref(), &plan.cancel)
                {
                    Ok(session) => {
                        let mut state = inner.lock();
                        if state.meeting_id.as_deref() == Some(&plan.meeting_id)
                            && state.session.is_none()
                        {
                            state.session = Some(session.clone());
                        }
                        if state.generation != plan.generation || cancelled(&plan.cancel) {
                            return;
                        }
                        session
                    }
                    Err(failure) => {
                        if inner.lock().generation == plan.generation && !cancelled(&plan.cancel) {
                            inner.finish(plan.generation, "", Err(failure));
                        }
                        return;
                    }
                }
            }
        }
    };
    if cancelled(&plan.cancel) {
        return;
    }
    let result = inner
        .agent
        .ask(&session, &plan.prompt, REQUEST_TIMEOUT, &plan.cancel);
    if cancelled(&plan.cancel) {
        return;
    }
    match result {
        Ok(reply) => inner.finish(plan.generation, &session, Ok(&reply)),
        Err(failure) => inner.finish(plan.generation, &session, Err(failure)),
    }
}

/// Reads the meeting manifest metadata for a recording when it exists.
pub fn meeting_metadata(meeting_id: &str, fallback_title: &str) -> MeetingMetadata {
    context::load_metadata(meeting_id, fallback_title)
}

static ACTIVE_CANCELS: Mutex<Vec<std::sync::Weak<AtomicBool>>> = Mutex::new(Vec::new());

fn register_cancel(cancel: &Arc<AtomicBool>) {
    let mut active = ACTIVE_CANCELS
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    active.retain(|weak| weak.strong_count() > 0);
    active.push(Arc::downgrade(cancel));
}

fn cancel_active() {
    let mut active = ACTIVE_CANCELS
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    active.retain(|weak| {
        if let Some(cancel) = weak.upgrade() {
            cancel.store(true, Ordering::Release);
            true
        } else {
            false
        }
    });
}

/// Keeps in-flight research in step with Labs › Meeting research: turning it
/// off cancels active requests at once, before the next transcript pass
/// clears the card.
pub(crate) fn reconcile_lab(on: bool) {
    if !on {
        cancel_active();
    }
}

/// Cancels every in-flight research request for app quit.
pub(crate) fn cancel_all() {
    cancel_active();
}

#[cfg(test)]
#[path = "research/tests.rs"]
mod tests;
