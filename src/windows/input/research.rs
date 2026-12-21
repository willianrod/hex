//! Labs › Meeting research shortcut: its held-key state and key handling.

use color_eyre::eyre::Result;

use super::{
    CallbackState, Disposition, Handled, HotkeyAction, WindowsHotkey, chord_virtual_key,
    holds_menu, send_event,
};

/// The research shortcut's virtual key and whether its key is held after Hex
/// already consumed the press.
#[derive(Default)]
pub(super) struct State {
    vk: Option<u32>,
    down: bool,
}

impl State {
    /// Resolves the shortcut's key, refusing a keyless binding on Windows.
    pub(super) fn new(binding: Option<&WindowsHotkey>) -> Result<Self> {
        Ok(Self {
            vk: chord_virtual_key(binding, "Meeting research shortcut")?,
            down: false,
        })
    }

    /// Forgets a held key when hook processing is suspended for chord capture.
    pub(super) fn reset(&mut self) {
        self.down = false;
    }
}

/// Handles a key event for the global research shortcut: only an actively
/// recording meeting with the lab on consumes the chord; outside that the app
/// receives it as usual and research stays inert. `None` when the event is
/// not for this shortcut or its gate is closed.
pub(super) fn process(
    state: &mut CallbackState,
    vk: u32,
    is_down: bool,
    is_up: bool,
    time: u32,
) -> Option<Handled> {
    let matches = {
        let key = &state.research_state;
        key.vk == Some(vk)
            && (key.down
                || (is_down
                    && !state.dirty
                    && crate::meeting::research::shortcut_active()
                    && state
                        .research
                        .as_ref()
                        .is_some_and(|binding| state.holds(binding))))
    };
    if !matches {
        return None;
    }
    state.mask_release |= is_down && holds_menu(state.research.as_ref());
    if is_down && !state.research_state.down {
        state.research_state.down = true;
        send_event(state, HotkeyAction::MeetingResearch, time);
    } else if is_up {
        state.research_state.down = false;
    }
    Some(Handled::own(Disposition::Suppress))
}
