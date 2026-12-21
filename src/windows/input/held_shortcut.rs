//! A global shortcut whose key fires once on press and consumes its repeat
//! and release: Labs › Meeting research and Screen recording share this
//! held-key state and handler, parameterized by their binding field, action,
//! and gate.

use color_eyre::eyre::Result;

use super::{
    CallbackState, Disposition, Handled, HotkeyAction, WindowsHotkey, chord_virtual_key,
    holds_menu, send_event,
};

/// Which shortcut in [`CallbackState`] this handler drives.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Kind {
    MeetingResearch,
    ScreenRecording,
}

impl Kind {
    fn label(self) -> &'static str {
        match self {
            Self::MeetingResearch => "Meeting research shortcut",
            Self::ScreenRecording => "Screen recording shortcut",
        }
    }

    fn binding(self, state: &CallbackState) -> Option<&WindowsHotkey> {
        match self {
            Self::MeetingResearch => state.research.as_ref(),
            Self::ScreenRecording => state.screen_recording.as_ref(),
        }
    }

    /// Whether a press waits for the prior hold to end and its modifiers to
    /// clear before firing. Meeting research does; screen recording does not.
    fn waits_for_clean_press(self) -> bool {
        match self {
            Self::MeetingResearch => true,
            Self::ScreenRecording => false,
        }
    }

    fn held(self, state: &CallbackState) -> &State {
        match self {
            Self::MeetingResearch => &state.research_state,
            Self::ScreenRecording => &state.screen_recording_state,
        }
    }

    fn held_mut(self, state: &mut CallbackState) -> &mut State {
        match self {
            Self::MeetingResearch => &mut state.research_state,
            Self::ScreenRecording => &mut state.screen_recording_state,
        }
    }

    fn action(self) -> HotkeyAction {
        match self {
            Self::MeetingResearch => HotkeyAction::MeetingResearch,
            Self::ScreenRecording => HotkeyAction::ScreenRecording,
        }
    }

    /// Resolves this shortcut's key, refusing a keyless binding on Windows.
    pub(super) fn new_state(self, binding: Option<&WindowsHotkey>) -> Result<State> {
        Ok(State {
            vk: chord_virtual_key(binding, self.label())?,
            down: false,
        })
    }
}

/// The shortcut's virtual key and whether its key is held after Hex already
/// handled the first press.
#[derive(Default)]
pub(super) struct State {
    vk: Option<u32>,
    down: bool,
}

impl State {
    /// Forgets a held key when hook processing is suspended for chord capture.
    pub(super) fn reset(&mut self) {
        self.down = false;
    }
}

/// Handles a key event for a gated key-press shortcut: its first press fires
/// the kind's action when `gate` is open, and its repeats and release are
/// Hex's own. `None` when the event is not for this shortcut or its gate is
/// closed.
pub(super) fn process(
    state: &mut CallbackState,
    kind: Kind,
    vk: u32,
    is_down: bool,
    is_up: bool,
    time: u32,
    gate: impl FnOnce() -> bool,
) -> Option<Handled> {
    let matches = {
        let held = kind.held(state);
        held.vk == Some(vk)
            && (held.down
                || (is_down
                    && (!kind.waits_for_clean_press() || !state.dirty)
                    && gate()
                    && kind
                        .binding(state)
                        .is_some_and(|binding| state.holds(binding))))
    };
    if !matches {
        return None;
    }
    state.mask_release |= is_down && holds_menu(kind.binding(state));
    let fire = is_down && !kind.held(state).down;
    if fire {
        kind.held_mut(state).down = true;
    } else if is_up {
        kind.held_mut(state).down = false;
    }
    if fire {
        send_event(state, kind.action(), time);
    }
    Some(Handled::own(Disposition::Suppress))
}
