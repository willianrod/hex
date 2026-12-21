//! The global research shortcut's trigger path and shortcut-target ownership.
//! Only an active recording whose lab is on can be triggered, and nothing
//! here touches Hex's window or focus.

use std::sync::Arc;

use super::{Controller, ControllerInner, lab_enabled, lifecycle};

impl Controller {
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
    #[cfg(test)]
    pub(crate) fn deactivate_shortcut(&self) {
        lifecycle::clear_shortcut_target(&self.inner);
    }
}

impl ControllerInner {
    fn trigger_from_shortcut(self: &Arc<Self>) -> bool {
        if !self.shortcut_gate_open() {
            return false;
        }
        self.trigger_from_shortcut_rechecked()
    }

    /// Rechecks the lab, halt, and active-recording gates under the controller
    /// lock before starting a request, so a lab-off reconciliation that ran
    /// after the precheck cannot leave a stale request or card behind.
    pub(super) fn trigger_from_shortcut_rechecked(self: &Arc<Self>) -> bool {
        let (plan, update) = {
            let mut state = self.lock();
            if !self.shortcut_gate_open() {
                return false;
            }
            let Some(meeting_id) = state.meeting_id.clone() else {
                return false;
            };
            let entries = Arc::clone(&state.latest_entries);
            let metadata = state.latest_metadata.clone();
            self.start_locked(&mut state, &meeting_id, &entries, &metadata, None)
        };
        self.notify_and_launch(plan, update);
        true
    }

    fn shortcut_gate_open(&self) -> bool {
        !self.halted.load(std::sync::atomic::Ordering::Acquire)
            && lab_enabled()
            && crate::meeting::active::recording()
    }
}

/// Whether a global research shortcut may act now: the lab is on and a
/// meeting is actively recording (not starting, stopping, or transcribing).
pub(super) fn shortcut_active() -> bool {
    lab_enabled() && crate::meeting::active::recording()
}

/// Handles the global research shortcut: only an active recording whose lab
/// is on and whose controller has observed the meeting can be triggered, and
/// nothing here touches Hex's window or focus.
pub(super) fn trigger_from_shortcut() -> bool {
    let Some(inner) = lifecycle::active_shortcut_controller() else {
        return false;
    };
    inner.trigger_from_shortcut()
}
