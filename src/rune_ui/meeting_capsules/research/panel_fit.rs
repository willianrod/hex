//! Card-only handoff and panel/pill corner coordination for the shared
//! research card.

use std::time::Duration;

use rune::Tx;

use super::super::{Capsule, Pill, PillModel, State as CapsuleState};

impl Capsule {
    pub(crate) fn dismiss_research(&mut self, tx: &mut Tx) {
        let close_card_only =
            self.card_only && matches!(self.state, CapsuleState::AutoStarted { .. });
        self.research.dismiss();
        if close_card_only {
            self.deadlines.panel = None;
            self.close();
        } else {
            self.fit_research_window();
        }
        self.stir(tx);
    }

    /// The automatic-start notice has run its stay: if the shared research
    /// card is still open, the same panel window keeps showing only that card
    /// instead of closing and handing off to a second overlapping pill window.
    pub(crate) fn enter_card_only_auto_started(&mut self) -> bool {
        if matches!(self.state, CapsuleState::AutoStarted { .. }) && self.research.shows_card() {
            self.card_only = true;
            self.deadlines.panel = None;
            self.fit_research_window();
            true
        } else {
            false
        }
    }

    /// A card-only automatic-start panel closes once its research card is
    /// gone, whether the reader closed it or a stop or lab change cleared it.
    pub(crate) fn close_card_only_without_card(&mut self, tx: &mut Tx) -> bool {
        if self.card_only
            && matches!(self.state, CapsuleState::AutoStarted { .. })
            && !self.research.shows_card()
        {
            self.deadlines.panel = None;
            self.close();
            tx.wake_after(Duration::ZERO);
            true
        } else {
            false
        }
    }

    /// The automatic-start ✕ or a panel ✕ lets an open research card take the
    /// panel window alone rather than dismissing the card with the notice.
    pub(crate) fn dismiss_panel_or_card(&mut self, tx: &mut Tx) {
        if !self.enter_card_only_auto_started() {
            self.close();
        }
        self.stir(tx);
    }
}

impl Pill {
    /// Hides or restores the recording/card window while the panel window
    /// presents the corner surface, so the two overlays never draw on top of
    /// each other.
    pub(crate) fn set_panel_showing(&self, showing: bool) {
        let mut model = self.lock();
        if model.set_panel_showing(showing) {
            let _ = self.reconcile_locked(&mut model, false);
        }
    }
}

impl PillModel {
    /// Marks that the panel window currently owns the saved corner surface.
    /// Returns whether the flag changed.
    pub(crate) fn set_panel_showing(&mut self, showing: bool) -> bool {
        if self.panel_showing == showing {
            return false;
        }
        self.panel_showing = showing;
        true
    }
}
