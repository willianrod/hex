//! The research card attached to the recording capsule: its shared card
//! state between the recording and panel windows, the per-recording
//! controller wiring, and Escape-to-close on the capsule or host key path.
//! The card leaves the capsule running until Close, replacement, or meeting
//! stop; it also stays visible beside the call-ended notice while the
//! meeting still records and returns with Keep recording.

use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Instant;

use rune::{OverlayHandle, Tx};

#[cfg(not(target_os = "windows"))]
use super::metrics::WindowLabs;
use super::metrics::call_ended_window_size;
use super::{Capsule, Pill, State as CapsuleState};
use crate::meeting::research::{
    Card, CardUpdate, Controller, lab_enabled, load_metadata, opencode::OpenCodeAgent,
};

mod card;

pub(super) use card::card;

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
    generation: u64,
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

    /// Stops any research work and discards the card without a callback.
    pub(super) fn stop(&self) {
        let controller = {
            let mut shared = self.lock();
            shared.card = None;
            shared.meeting_id = None;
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
        shared.card = None;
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
        shared.generation = generation;
        shared.card = None;
    }

    /// Removes the controller and card; returns whether a card was visible.
    pub(super) fn uninstall(&self) -> bool {
        let mut shared = self.lock();
        shared.controller = None;
        shared.meeting_id = None;
        shared.generation = 0;
        shared.card.take().is_some()
    }

    pub(super) fn apply(&self, update: &CardUpdate) -> bool {
        let mut shared = self.lock();
        if shared.controller.is_none()
            || shared.meeting_id.is_none()
            || update.generation < shared.generation
        {
            return false;
        }
        shared.generation = update.generation;
        shared.card = update.card.clone();
        true
    }

    #[cfg(test)]
    pub(super) fn set_card(&self, card: Option<Card>) {
        self.lock().card = card;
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

/// Capsule key policy at overlay creation: only a dev macOS build with
/// Labs › Meeting research on needs capsule keys for Escape-to-close; stable
/// builds and lab-off keep the capsule's original non-key behavior. The lab
/// descriptor already restricts availability to macOS developer builds.
pub(super) fn capsule_key_policy() -> rune::KeyPolicy {
    if lab_enabled() {
        rune::KeyPolicy::OnDemand
    } else {
        rune::KeyPolicy::None
    }
}

/// Escape closes the research card while the capsule overlay has focus or the
/// host key path delivers it, without closing the recording capsule itself.
/// Inert while the lab is off or no card is shown.
pub(super) fn overlay_key(capsule: &mut Capsule, event: &rune::KeyEvent, tx: &mut Tx) -> bool {
    event.key == rune::Key::Escape && capsule.escape_research(tx)
}

/// Registers the macOS host key hook for a lab enabled after launch, when
/// Rune's overlay was created with `KeyPolicy::None`.
#[cfg(target_os = "macos")]
pub(super) fn install_host_escape(pill: OverlayHandle<Capsule>, panel: OverlayHandle<Capsule>) {
    crate::suppression::set_research_escape_hook(Some(Arc::new(move || {
        let pill = pill.clone();
        pill.update(|capsule, tx| {
            capsule.escape_research(tx);
        });
        let panel = panel.clone();
        panel.update(|capsule, tx| {
            capsule.escape_research(tx);
        });
    })));
}

impl Capsule {
    pub(super) fn dismiss_research(&mut self, tx: &mut Tx) {
        self.research.dismiss();
        self.fit_research_window();
        self.stir(tx);
    }

    /// Escape closes the card on a live recording or call-ended notice.
    pub(super) fn escape_research(&mut self, tx: &mut Tx) -> bool {
        if !lab_enabled()
            || !matches!(
                self.state,
                CapsuleState::Recording {
                    stopping: false,
                    ..
                } | CapsuleState::CallEnded { .. }
            )
            || self.research.card().is_none()
        {
            return false;
        }
        self.dismiss_research(tx);
        true
    }

    /// Applies a research card update only while this capsule is live, the
    /// controller is installed for a recording, and the update is not older
    /// than the newest generation applied here.
    pub(super) fn apply_research_card(&mut self, update: &CardUpdate) -> bool {
        let live = match &self.state {
            CapsuleState::Recording {
                stopping: false, ..
            } => true,
            // The pill may be hidden while its recording continues (the
            // call-ended prompt or the indicator setting); updates still land
            // in the shared card state and the visible window redraws.
            CapsuleState::Empty | CapsuleState::CallEnded { .. } => true,
            _ => false,
        };
        if !live || !self.research.apply(update) {
            return false;
        }
        self.fit_research_window();
        true
    }

    /// Resizes this capsule's window to fit the research card for its current
    /// state and active labs, including a lab enabled after launch and an
    /// accepted offer's inherited window.
    pub(super) fn fit_research_window(&mut self) {
        #[cfg(target_os = "windows")]
        {
            match &self.state {
                CapsuleState::Recording { .. } => self.fit_recording_window(),
                CapsuleState::CallEnded { .. } => {
                    if let Some(resize) = &self.resize {
                        resize(call_ended_window_size());
                    }
                }
                _ => {}
            }
        }
        #[cfg(not(target_os = "windows"))]
        {
            let size = match &self.state {
                CapsuleState::Recording { recording, .. } => {
                    if self.presentation.inherits_offer_window() {
                        WindowLabs::current().fit_inherited(self.presentation.window())
                    } else {
                        super::recording_window_size(None, Some(recording))
                    }
                }
                CapsuleState::CallEnded { .. } => call_ended_window_size(),
                _ => return,
            };
            if let Some(resize) = &self.resize {
                resize(size);
            }
        }
    }
}

/// Per-recording research wiring driven by the capsule's one-second tick:
/// creates the controller, feeds transcript observations with meeting
/// metadata, and tears everything down on stop or lab off.
#[derive(Default)]
pub(super) struct ResearchWiring {
    controller: Option<Controller>,
    installed: bool,
}

impl ResearchWiring {
    /// Reconciles the controller with stopping and the lab gate before the
    /// transcript read; a read error never skips teardown.
    pub(super) fn sync(&mut self, pill: &Pill, lab_on: bool, stopping: bool) {
        if stopping {
            if let Some(current) = self.controller.take() {
                current.halt();
            }
        } else if !lab_on && let Some(current) = &self.controller {
            current.lab_off();
        }
        if (!lab_on || stopping) && self.installed {
            let had_card = pill.research.uninstall();
            self.installed = false;
            if had_card {
                pill.stir_research_views();
            }
        }
    }

    /// Feeds one transcript observation while the lab is on and the
    /// recording is live.
    pub(super) fn observe(
        &mut self,
        pill: &Pill,
        meeting_id: &str,
        entries: &[crate::meeting::TranscriptEntry],
    ) {
        let mut fresh = false;
        if self.controller.is_none() {
            let current = Controller::new(
                Arc::new(OpenCodeAgent::new()),
                card_callback(pill.handle.clone(), pill.panel.clone()),
            );
            current.prime(meeting_id, entries);
            pill.research
                .install(current.clone(), meeting_id, current.generation());
            self.controller = Some(current);
            self.installed = true;
            fresh = true;
        }
        if !self.installed
            && let Some(current) = &self.controller
        {
            pill.research
                .install(current.clone(), meeting_id, current.generation());
            self.installed = true;
        }
        if !fresh && let Some(current) = &self.controller {
            let metadata = load_metadata(meeting_id, &pill.title());
            current.observe(meeting_id, entries, &metadata, Instant::now());
        }
    }

    /// Tears down the controller and card when the recording loop exits.
    pub(super) fn stop(&mut self, pill: &Pill) {
        if self.installed {
            let had_card = pill.research.uninstall();
            self.installed = false;
            if had_card {
                pill.stir_research_views();
            }
        }
        if let Some(controller) = self.controller.take() {
            controller.halt();
        }
    }
}

/// Builds the callback that updates both capsule windows from the research
/// controller, ignoring stale updates once the card was dismissed or replaced.
fn card_callback(
    pill: OverlayHandle<Capsule>,
    panel: OverlayHandle<Capsule>,
) -> Arc<dyn Fn(CardUpdate) + Send + Sync> {
    Arc::new(move |update| {
        let first = update.clone();
        let handle = pill.clone();
        handle.update(move |capsule, tx| {
            if capsule.apply_research_card(&first) {
                capsule.stir(tx);
            }
        });
        let handle = panel.clone();
        handle.update(move |capsule, tx| {
            if capsule.apply_research_card(&update) {
                capsule.stir(tx);
            }
        });
    })
}

#[cfg(test)]
#[path = "research/tests.rs"]
mod tests;
