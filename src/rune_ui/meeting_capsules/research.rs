//! The research card attached to the recording capsule: its shared card
//! state between the recording and panel windows, the per-recording
//! controller wiring, and Escape-to-close while the capsule is key.
//! The card leaves the capsule running until Close, replacement, or meeting
//! stop; it also stays visible beside the call-ended notice while the
//! meeting still records and returns with Keep recording, and appears alone
//! when the recording indicator is hidden.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use rune::{LiveRegion, OverlayHandle, Tx};

use super::metrics::{COPIED_FEEDBACK, WindowLabs};
use super::{Capsule, Pill, Recording, State as CapsuleState};
use crate::desktop::i18n::{tr, tr_fill};
use crate::meeting::research::{
    Card, CardStatus, CardUpdate, Controller, lab_enabled, load_metadata, normalized_question,
    opencode::OpenCodeAgent,
};

mod card;
mod panel_fit;

pub(super) use card::{card, has_primary};

/// The shared card state both the recording capsule and the panel capsule
/// read, so the card shown on one is never stranded on a hidden window.
#[derive(Clone, Default)]
pub(super) struct State {
    shared: Arc<Mutex<Shared>>,
}

#[derive(Default)]
struct Shared {
    card: Option<Card>,
    controller: Option<Controller>,
    meeting_id: Option<String>,
    /// The installed controller's identity; teardown and updates must match.
    owner: Option<u64>,
    generation: u64,
    /// Changes when the shared card is cleared outside a card update, so each
    /// window resets its per-window seen card and never announces a stale
    /// transition.
    clear_epoch: u64,
    copied: Option<Instant>,
    /// The reader moved the research answer scroll area by hand while the
    /// current card streamed, so completing must leave that position alone.
    user_scrolled: Arc<AtomicBool>,
}

impl Shared {
    /// Discards any shown card and copied feedback; returns whether a card
    /// was visible.
    fn clear_card(&mut self) -> bool {
        self.clear_epoch = self.clear_epoch.wrapping_add(1);
        self.copied = None;
        self.card.take().is_some()
    }
}

/// One window's previous view of the shared card, used to derive card
/// transitions without racing another window that applied the same update.
#[derive(Clone, Debug, Default)]
pub(super) struct Seen {
    epoch: u64,
    card: Option<SeenCard>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct SeenCard {
    question: Option<String>,
    working: bool,
    complete: bool,
}

impl SeenCard {
    fn from_card(card: &Card) -> Self {
        Self {
            question: normalized_question(card.question.as_deref()).map(str::to_owned),
            working: matches!(card.status, CardStatus::Working { .. }),
            complete: card.is_complete(),
        }
    }
}

/// The user-visible effects of one card update, derived against a single
/// window's previous card.
pub(super) struct CardEffect {
    reset_scroll: bool,
    question: Option<String>,
    complete: bool,
    scroll_top: bool,
}

impl CardEffect {
    fn between(before: Option<&SeenCard>, after: Option<&SeenCard>) -> Self {
        let working = after.is_some_and(|card| card.working);
        let complete = after.is_some_and(|card| card.complete);
        Self {
            reset_scroll: working && !before.is_some_and(|card| card.working),
            question: match (before, after) {
                (Some(before), Some(after)) => after
                    .question
                    .as_ref()
                    .filter(|question| before.question.as_deref() != Some(question.as_str()))
                    .cloned(),
                _ => None,
            },
            complete: complete && !before.is_some_and(|card| card.complete),
            scroll_top: complete && before.is_some_and(|card| card.working),
        }
    }
}

/// One locked read of the visible card, its copied feedback, and whether a
/// meeting record is known, for rendering the card.
#[derive(Clone, Debug)]
pub(super) struct CardView {
    pub card: Option<Card>,
    pub copied: bool,
    pub has_meeting: bool,
}

impl State {
    fn lock(&self) -> MutexGuard<'_, Shared> {
        self.shared
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub(super) fn card(&self) -> Option<Card> {
        self.lock().card.clone()
    }

    pub(super) fn view(&self) -> CardView {
        let shared = self.lock();
        CardView {
            card: shared.card.clone(),
            copied: shared
                .copied
                .is_some_and(|at| at.elapsed() < COPIED_FEEDBACK),
            has_meeting: shared.meeting_id.is_some(),
        }
    }

    /// The shared flag the answer scroll viewport sets when the reader scrolls it.
    pub(super) fn scroll_flag(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.lock().user_scrolled)
    }

    fn user_scrolled(&self) -> bool {
        self.lock().user_scrolled.load(Ordering::Relaxed)
    }

    fn reset_user_scroll(&self) {
        self.lock().user_scrolled.store(false, Ordering::Relaxed);
    }

    pub(super) fn shows_card(&self) -> bool {
        lab_enabled() && self.card().is_some()
    }

    /// The controller when the visible card can start a save: lab on, meeting
    /// known, card complete, and not saving or saved.
    pub(super) fn savable_controller(&self) -> Option<Controller> {
        if !lab_enabled() {
            return None;
        }
        let shared = self.lock();
        if shared.meeting_id.is_none()
            || !shared
                .card
                .as_ref()
                .is_some_and(crate::meeting::research::Card::can_save)
        {
            return None;
        }
        shared.controller.clone()
    }

    /// Whether the card's Copy action just showed its feedback.
    #[cfg(test)]
    pub(super) fn copied(&self) -> bool {
        self.lock()
            .copied
            .is_some_and(|at| at.elapsed() < COPIED_FEEDBACK)
    }

    pub(super) fn mark_copied(&self) {
        self.lock().copied = Some(Instant::now());
    }

    /// Stops any research work and discards the card without a callback.
    pub(super) fn stop(&self) {
        let controller = {
            let mut shared = self.lock();
            shared.clear_card();
            shared.meeting_id = None;
            shared.owner = None;
            shared.generation = 0;
            shared.controller.take()
        };
        if let Some(controller) = controller {
            controller.halt();
        }
    }

    /// Closes the card from its Close action, cancelling any in-flight
    /// request and keeping the meeting's research session for later.
    pub(super) fn dismiss(&self) -> u64 {
        let mut shared = self.lock();
        shared.clear_card();
        let generation = if let Some(controller) = &shared.controller {
            controller.dismiss()
        } else {
            shared.generation
        };
        shared.generation = generation;
        generation
    }

    pub(super) fn is_for(&self, meeting_id: &str) -> bool {
        self.lock().meeting_id.as_deref() == Some(meeting_id)
    }

    pub(super) fn install(&self, controller: Controller, meeting_id: &str, generation: u64) {
        let mut shared = self.lock();
        shared.controller = Some(controller);
        shared.meeting_id = Some(meeting_id.to_owned());
        shared.owner = shared.controller.as_ref().map(Controller::owner);
        shared.generation = generation;
        shared.clear_card();
    }

    /// Removes the controller and card only if `owner` still owns the shared
    /// state; returns whether a card was visible. A teardown from a previous
    /// recording never clears the next recording's controller or card.
    pub(super) fn uninstall(&self, owner: u64) -> bool {
        let mut shared = self.lock();
        if shared.owner != Some(owner) {
            return false;
        }
        let had_card = shared.clear_card();
        shared.controller = None;
        shared.meeting_id = None;
        shared.owner = None;
        shared.generation = 0;
        had_card
    }

    /// Applies a card update without a window's transition tracking, for
    /// tests that only need the shared state updated.
    #[cfg(test)]
    pub(super) fn apply(&self, update: &CardUpdate) -> bool {
        self.apply_for_window(&mut Seen::default(), update)
            .is_some()
    }

    /// Applies a card update to the shared state and reports what changed
    /// from this window's previous seen card. Each window tracks its own
    /// previous card, so a hidden window applying first never consumes the
    /// transition a visible window needs for announcements and scroll-to-top.
    fn apply_for_window(&self, seen: &mut Seen, update: &CardUpdate) -> Option<CardEffect> {
        let mut shared = self.lock();
        if shared.controller.is_none()
            || shared.meeting_id.is_none()
            || shared.owner != Some(update.owner)
            || update.generation < shared.generation
        {
            return None;
        }
        if seen.epoch != shared.clear_epoch {
            seen.epoch = shared.clear_epoch;
            seen.card = None;
        }
        let before = seen.card.clone();
        shared.generation = update.generation;
        if update.card.as_ref().is_none_or(|card| !card.is_complete()) {
            shared.copied = None;
        }
        shared.card = update.card.clone();
        let after = update.card.as_ref().map(SeenCard::from_card);
        let effect = CardEffect::between(before.as_ref(), after.as_ref());
        seen.card = after;
        Some(effect)
    }

    #[cfg(test)]
    pub(super) fn set_card(&self, card: Option<Card>) {
        self.lock().card = card;
    }

    #[cfg(test)]
    pub(super) fn set_meeting_id(&self, id: Option<&str>) {
        self.lock().meeting_id = id.map(str::to_owned);
    }

    #[cfg(test)]
    pub(super) fn has_controller(&self) -> bool {
        self.lock().controller.is_some()
    }

    #[cfg(test)]
    pub(super) fn generation(&self) -> u64 {
        self.lock().generation
    }
}

/// Whether this build can give the capsule overlays keyboard focus for the
/// research card's Escape key. Rune fixes an overlay's key policy at
/// creation, so a dev macOS build enables it from launch and a lab enabled
/// later works without a global Escape hook. A dev Windows build enables it
/// only when the lab was on at launch, keeping the capsules non-activating
/// while the lab is off; toggling the lab after launch takes effect at the
/// next launch. Stable builds and other OSes keep `KeyPolicy::None`.
pub(super) fn capsule_keys_supported() -> bool {
    let feature = crate::labs::Feature::MeetingResearch;
    if !feature.shipped() || !feature.on_this_os() {
        return false;
    }
    // macOS enables capsule keys from launch so a lab enabled later works
    // without a restart; Windows enables them only when the lab was on at
    // launch, keeping the capsules non-activating while it is off.
    cfg!(target_os = "macos") || lab_enabled()
}

pub(super) fn capsule_key_policy() -> rune::KeyPolicy {
    if capsule_keys_supported() {
        rune::KeyPolicy::OnDemand
    } else {
        rune::KeyPolicy::None
    }
}

/// Installs the capsule's Escape handler when its overlay policy can take
/// keys; other builds leave `on_key` unset.
pub(super) fn configure_overlay(spec: rune::OverlaySpec<Capsule>) -> rune::OverlaySpec<Capsule> {
    if capsule_keys_supported() {
        spec.on_key(overlay_key)
    } else {
        spec
    }
}

/// Escape closes the research card while the capsule overlay has focus,
/// without closing the recording capsule itself. Inert while the lab is off
/// or no card is shown; other applications' Escape never reaches it.
pub(super) fn overlay_key(capsule: &mut Capsule, event: &rune::KeyEvent, tx: &mut Tx) -> bool {
    event.key == rune::Key::Escape && capsule.escape_research(tx)
}

impl Capsule {
    /// Copies the completed question, answer, and sources as readable text,
    /// showing brief feedback on the card.
    pub(super) fn copy_research(&mut self, tx: &mut Tx) {
        let Some(text) = self.research.card().and_then(|card| card.copy_text()) else {
            return;
        };
        tx.copy(text);
        self.research.mark_copied();
        tx.wake_after(COPIED_FEEDBACK);
    }

    /// Saves the completed card into its meeting record off the UI thread.
    /// Inert while the lab is off, the card is incomplete or already saved,
    /// or no meeting is known. A spawn failure surfaces the card's retryable
    /// save error instead of leaving it Ready.
    pub(super) fn save_research(&mut self, tx: &mut Tx) {
        let Some(controller) = self.research.savable_controller() else {
            return;
        };
        self.spawn_research_save(controller, tx, spawn_save_worker);
    }

    fn spawn_research_save(
        &mut self,
        controller: Controller,
        tx: &mut Tx,
        spawn: impl FnOnce(Controller) -> std::io::Result<()>,
    ) {
        if spawn(controller.clone()).is_ok() {
            self.stir(tx);
        } else {
            controller.fail_save();
            self.stir(tx);
            tracing::warn!("could not start research save worker");
        }
    }

    /// Escape closes the card on a live recording or call-ended notice.
    pub(super) fn escape_research(&mut self, tx: &mut Tx) -> bool {
        if !lab_enabled() || !self.shows_research_card() || self.research.card().is_none() {
            return false;
        }
        self.dismiss_research(tx);
        true
    }

    /// Whether this capsule's drawn state can show the shared research card:
    /// a live recording (not stopping), the call-ended notice, the
    /// automatic-start notice, or a reminder/offer shown while a recording
    /// preserves the card.
    pub(super) fn shows_research_card(&self) -> bool {
        matches!(
            self.drawn(),
            Some(
                CapsuleState::Recording {
                    stopping: false,
                    ..
                } | CapsuleState::CallEnded { .. }
                    | CapsuleState::AutoStarted { .. }
            )
        ) || (matches!(
            self.drawn(),
            Some(CapsuleState::Reminder { .. } | CapsuleState::Offer { .. })
        ) && crate::meeting::active::recording())
    }

    /// Applies a research card update shared by both capsule windows. The
    /// shared state rejects stale generations and updates without an active
    /// controller, including after stop or lab off.
    #[cfg(test)]
    pub(super) fn apply_research_card(&mut self, update: &CardUpdate) -> bool {
        self.apply_research_card_tx(update, None)
    }

    /// [`Self::apply_research_card`] with a transaction to announce a resolved
    /// interpreted question and a newly completed answer to assistive readers.
    pub(super) fn apply_research_card_tx(
        &mut self,
        update: &CardUpdate,
        tx: Option<&mut Tx>,
    ) -> bool {
        let Some(effect) = self
            .research
            .apply_for_window(&mut self.research_seen, update)
        else {
            return false;
        };
        if effect.reset_scroll {
            self.research.reset_user_scroll();
        }
        if let Some(tx) = tx
            && self.currently_shows_research_card()
        {
            if let Some(question) = effect.question {
                tx.announce(tr_fill("Question: {}", &question), LiveRegion::Polite);
            }
            if effect.complete {
                tx.announce(tr("Answer ready"), LiveRegion::Polite);
            }
            if effect.scroll_top && !self.research.user_scrolled() {
                // Completion starts at the top unless the reader chose a position.
                tx.scroll_to_y("research-answer-scroll", 0.0);
            }
        }
        self.fit_research_window();
        true
    }

    /// Whether this capsule's current (not leaving-ghost) surface draws the
    /// research card, so only the window the reader sees announces and scrolls.
    fn currently_shows_research_card(&self) -> bool {
        matches!(
            self.state,
            CapsuleState::Recording {
                stopping: false,
                ..
            } | CapsuleState::CallEnded { .. }
                | CapsuleState::AutoStarted { .. }
        ) || (matches!(
            self.state,
            CapsuleState::Reminder { .. } | CapsuleState::Offer { .. }
        ) && crate::meeting::active::recording())
    }

    /// Resizes this capsule's window to fit the research card for its current
    /// state and active labs, including a lab enabled after launch and an
    /// accepted offer's inherited window.
    pub(super) fn fit_research_window(&mut self) {
        if !self.shows_research_card()
            || !matches!(
                self.state,
                CapsuleState::Recording { .. }
                    | CapsuleState::CallEnded { .. }
                    | CapsuleState::AutoStarted { .. }
                    | CapsuleState::Reminder { .. }
                    | CapsuleState::Offer { .. }
            )
        {
            return;
        }
        #[cfg(target_os = "windows")]
        if matches!(self.state, CapsuleState::Recording { .. }) {
            self.fit_recording_window();
            return;
        }
        if let Some(resize) = &self.resize {
            resize(self.window_size());
        }
    }
}

fn spawn_save_worker(controller: Controller) -> std::io::Result<()> {
    std::thread::Builder::new()
        .name("hex-meeting-research-save".into())
        .spawn(move || {
            let _ = controller.save();
        })
        .map(|_| ())
}

impl Pill {
    /// The recording title, while the model knows one.
    pub(super) fn title(&self) -> String {
        self.lock().title().unwrap_or_default().to_owned()
    }

    /// Resizes the recording and call-ended windows to fit the active card
    /// labs after a lab toggle or a card appearing mid-recording.
    pub(super) fn fit_research_windows(&self) {
        self.handle
            .update(|capsule, _| capsule.fit_research_window());
        self.panel
            .update(|capsule, _| capsule.fit_research_window());
    }

    /// Wakes both capsule windows so a shared research card change redraws.
    pub(super) fn stir_research_views(&self) {
        self.handle.update(|capsule, tx| capsule.stir(tx));
        self.panel.update(|capsule, tx| capsule.stir(tx));
    }
}

/// Per-recording research wiring driven by the capsule's one-second tick:
/// creates the controller, feeds transcript observations with meeting
/// metadata, and tears everything down on stop or lab off.
#[derive(Default)]
pub(super) struct ResearchWiring {
    controller: Option<Controller>,
    installed: bool,
    lab_on: bool,
    prepared: bool,
}

impl ResearchWiring {
    /// Reconciles the controller with stopping and the lab gate before the
    /// transcript read; a read error never skips teardown. Lab off resets the
    /// controller once on the on-to-off transition.
    pub(super) fn sync(&mut self, pill: &Pill, lab_on: bool, stopping: bool) {
        if stopping {
            self.stop(pill);
            return;
        }
        if self.lab_on
            && !lab_on
            && let Some(current) = &self.controller
        {
            current.lab_off();
            self.prepared = false;
        }
        self.lab_on = lab_on;
        if !lab_on {
            self.uninstall(pill);
        }
    }

    /// Creates the controller and makes it the shortcut target as the
    /// recording starts, before the first transcript read, so the research
    /// shortcut works immediately rather than after a tick or read.
    pub(super) fn prepare(&mut self, pill: &Pill, meeting_id: &str) {
        self.ensure_installed(pill, meeting_id);
        if !self.prepared
            && let Some(current) = &self.controller
        {
            let metadata = load_metadata(meeting_id, &pill.title());
            current.prepare(meeting_id, &metadata);
            self.prepared = true;
        }
        if let Some(current) = &self.controller {
            current.activate_shortcut();
        }
    }

    /// Feeds one transcript observation while the lab is on and the
    /// recording is live. The first transcript baselines the detector without
    /// evaluating old speech, as a newly attached observation always has.
    pub(super) fn observe(
        &mut self,
        pill: &Pill,
        meeting_id: &str,
        entries: &Arc<[crate::meeting::TranscriptEntry]>,
    ) {
        if !self.prepared {
            self.prepare(pill, meeting_id);
        }
        self.ensure_installed(pill, meeting_id);
        if let Some(current) = &self.controller {
            let metadata = load_metadata(meeting_id, &pill.title());
            current.observe_shared(meeting_id, Arc::clone(entries), &metadata, Instant::now());
            current.activate_shortcut();
        }
    }

    fn ensure_installed(&mut self, pill: &Pill, meeting_id: &str) {
        if self.controller.is_none() {
            let current = Controller::new(
                Arc::new(OpenCodeAgent::new()),
                card_callback(pill.handle.clone(), pill.panel.clone()),
            );
            pill.research
                .install(current.clone(), meeting_id, current.generation());
            self.controller = Some(current);
            self.installed = true;
            self.prepared = false;
        } else if !self.installed
            && let Some(current) = &self.controller
        {
            pill.research
                .install(current.clone(), meeting_id, current.generation());
            self.installed = true;
        }
    }

    /// Tears down the controller and card when the recording loop exits.
    pub(super) fn stop(&mut self, pill: &Pill) {
        self.uninstall(pill);
        self.prepared = false;
        if let Some(controller) = self.controller.take() {
            controller.halt();
        }
    }

    fn uninstall(&mut self, pill: &Pill) {
        if !self.installed {
            return;
        }
        self.installed = false;
        let Some(owner) = self.controller.as_ref().map(Controller::owner) else {
            return;
        };
        if pill.research.uninstall(owner) {
            pill.stir_research_views();
        }
    }
}

/// Whether a recording tick needs the live transcript at all: while the
/// research lab is on (matching, card state, card-only overlay) or the
/// recording indicator is shown. With both off, no capsule or research work
/// reads it from disk.
fn reads_live_transcript(lab_on: bool, indicator: bool) -> bool {
    lab_on || indicator
}

/// Runs the recording capsule's one-second tick: reconciles the pill with the
/// indicator setting, reads the in-call transcript off the main thread when
/// the indicator or research lab needs it, drives Radar and research only
/// while their labs are on, and tears research down when the recording stops.
/// The first tick runs immediately so recording research and its shortcut are
/// ready as soon as the recording starts.
pub(super) fn spawn_tick(pill: Pill, id: String) {
    std::thread::spawn(move || {
        let mut reader = crate::meeting::TranscriptReader::default();
        let mut radar_session = crate::meeting::radar::RadarSession::new();
        let mut research = ResearchWiring::default();
        let mut fitted_labs = WindowLabs::current();
        while pill.records(&id) {
            tick(
                &pill,
                &id,
                &mut reader,
                &mut radar_session,
                &mut research,
                &mut fitted_labs,
            );
            if !pill.records(&id) {
                break;
            }
            std::thread::sleep(Duration::from_secs(1));
        }
        research.stop(&pill);
    });
}

fn tick(
    pill: &Pill,
    id: &str,
    reader: &mut crate::meeting::TranscriptReader,
    radar_session: &mut crate::meeting::radar::RadarSession,
    research: &mut ResearchWiring,
    fitted_labs: &mut WindowLabs,
) {
    let labs = WindowLabs::current();
    if labs != *fitted_labs {
        pill.fit_research_windows();
        *fitted_labs = labs;
    }
    let mut visible = pill.reconcile().as_deref() == Some(id);
    let lab_on = lab_enabled();
    let indicator = crate::app_settings::meeting_indicator_enabled();
    let stopping = pill.lock().stopping(id);
    research.sync(pill, lab_on, stopping);
    if lab_on && !stopping {
        research.prepare(pill, id);
    }
    if !reads_live_transcript(lab_on, indicator) {
        return;
    }
    let (entries, changed) = match reader.read_shared(id) {
        Ok(read) => read,
        Err(error) => {
            tracing::debug!(%error, "could not read the in-call transcript");
            return;
        }
    };
    if lab_on && !stopping {
        research.observe(pill, id, &entries);
        if !visible
            && pill.research.shows_card()
            && !pill.lock().call_ended
            && pill.reconcile().as_deref() == Some(id)
        {
            visible = true;
        }
    }
    let radar_update = radar_session.observe(id, &entries, changed);
    if !visible || (!changed && radar_update.is_none()) {
        return;
    }
    let id = id.to_owned();
    pill.handle.update(move |capsule, tx| {
        if matches!(&capsule.state, CapsuleState::Recording { recording: Recording { id: shown, .. }, .. } if *shown == id)
        {
            if changed {
                capsule.live.entries = entries;
            }
            match radar_update {
                Some(crate::meeting::radar::RadarUpdate::Triggered(alert)) => {
                    capsule.radar.show(alert);
                    capsule.stir(tx);
                }
                Some(crate::meeting::radar::RadarUpdate::PreviewUpdated {
                    term,
                    speaker,
                    context,
                }) => {
                    if capsule.radar.update_preview(&term, speaker, context) {
                        capsule.stir(tx);
                    }
                }
                None => {}
            }
            // The call's first words make the open panel's foot taller.
            #[cfg(target_os = "windows")]
            capsule.fit_recording_window();
        }
    });
}

/// Builds the callback that updates both capsule windows from the research
/// controller, ignoring stale updates once the card was dismissed or replaced.
fn card_callback(
    pill: OverlayHandle<Capsule>,
    panel: OverlayHandle<Capsule>,
) -> Arc<dyn Fn(CardUpdate) + Send + Sync> {
    Arc::new(move |update| {
        for handle in [pill.clone(), panel.clone()] {
            let update = update.clone();
            handle.update(move |capsule, tx| {
                if capsule.apply_research_card_tx(&update, Some(tx)) {
                    capsule.stir(tx);
                }
            });
        }
    })
}

#[cfg(test)]
mod test_support;

#[cfg(test)]
#[path = "research/escape_tests.rs"]
mod escape_tests;

#[cfg(test)]
#[path = "research/card_tests.rs"]
mod card_tests;

#[cfg(test)]
#[path = "research/save_tests.rs"]
mod save_tests;

#[cfg(test)]
#[path = "research/race_tests.rs"]
mod race_tests;

#[cfg(test)]
#[path = "research/accent_tests.rs"]
mod accent_tests;

#[cfg(test)]
#[path = "research/tests.rs"]
mod tests;

#[cfg(test)]
#[path = "research/window_tests.rs"]
mod window_tests;
