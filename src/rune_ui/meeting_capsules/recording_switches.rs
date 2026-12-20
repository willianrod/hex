//! The open recording pill's switch rows, between Stop and the copies: Pause
//! or Resume (Labs › Pause meeting recordings, #4161), Mute or Unmute the
//! microphone (Labs › Mute the microphone while recording), and Labs ›
//! Meeting radar's call-audio mute. Each row shows only while its lab is on,
//! so with every lab off the pill is unchanged.

use rune::{El, Tx};

use super::super::controls::{PAUSE, Paint};
use super::metrics::{
    CAPSULE_INSET, FixedWindowHeights, NOTICE_HEIGHT, RECORDING_WINDOW, ROW_GAP, ROW_HEIGHT,
    WindowLabs, fixed_window_height,
};
use super::{Capsule, ControllerCommand};
use crate::desktop::i18n::tr;

fn pause_row_on() -> bool {
    crate::labs::meeting_pause()
}

fn mute_row_on() -> bool {
    crate::labs::meeting_microphone_mute()
}

/// The room the switch rows add to the open pill's action block.
pub(super) fn height() -> f32 {
    room(pause_row_on(), mute_row_on(), crate::labs::meeting_radar())
}

/// The room the switch rows take with these labs on: one row and the gap
/// under it each.
pub(super) fn room(pause: bool, mute: bool, radar: bool) -> f32 {
    let rows = [pause, mute, radar].into_iter().filter(|on| *on).count();
    rows as f32 * (ROW_HEIGHT + ROW_GAP)
}

/// The recording capsule's window outside Windows, where it stays at its
/// largest: [`RECORDING_WINDOW`], grown only when the open pill (with its
/// notice, foot and switch rows) and a Labs › Meeting radar alert card
/// stacked beside it would not fit. With the switch labs off it never grows.
pub(super) fn fixed_window() -> (f32, f32) {
    fixed_window_with(height(), WindowLabs::current())
}

/// [`fixed_window`] with the switch rows' room and the card labs given explicitly.
pub(super) fn fixed_window_with(switches: f32, labs: WindowLabs) -> (f32, f32) {
    let open = super::panel::open_height_without_notice()
        + switches
        + NOTICE_HEIGHT
        + super::panel::LINK_FOOT
        + 2. * CAPSULE_INSET;
    (
        RECORDING_WINDOW.0,
        fixed_window_height(
            FixedWindowHeights {
                open,
                base: RECORDING_WINDOW.1,
                rest: super::panel::rest_window(None).1,
            },
            labs,
        ),
    )
}

/// The switch rows the open pill draws over its copies, in order.
pub(super) fn rows(p: Paint, capsule: &Capsule, open: bool) -> Vec<El> {
    let presence = capsule.action_presence(1).opacity;
    let mut rows = Vec::new();
    if pause_row_on() {
        let paused = crate::meeting::recording_paused();
        let (key, glyph, label) = if paused {
            (
                "resume-recording",
                &crate::rune_ui::icons::PLAY,
                tr("Resume recording"),
            )
        } else {
            ("pause-recording", &PAUSE, tr("Pause recording"))
        };
        rows.push(super::panel::panel_row(
            p,
            key,
            glyph,
            label,
            None,
            true,
            false,
            open,
            presence,
            toggle_pause,
        ));
    }
    if mute_row_on() {
        let muted = crate::meeting::microphone_muted();
        let (key, glyph, label) = if muted {
            (
                "unmute-microphone",
                &crate::rune_ui::icons::MIC,
                tr("Unmute microphone"),
            )
        } else {
            (
                "mute-microphone",
                &crate::rune_ui::icons::MIC_OFF,
                tr("Mute microphone"),
            )
        };
        rows.push(super::panel::panel_row(
            p,
            key,
            glyph,
            label,
            None,
            true,
            false,
            open,
            presence,
            toggle_microphone_mute,
        ));
    }
    rows.extend(super::radar::mute_row(p, capsule, open));
    rows
}

/// The switch flips here too, so the row and the notice change on this frame
/// rather than after the controller's next pass, which applies the same
/// request only while a recording runs with the lab on.
fn toggle_pause(capsule: &mut Capsule, tx: &mut Tx) {
    let next = !crate::meeting::recording_paused();
    crate::meeting::pause::set_recording_paused(next);
    capsule.send(ControllerCommand::SetRecordingPaused(next));
    capsule.stir(tx);
}

fn toggle_microphone_mute(capsule: &mut Capsule, tx: &mut Tx) {
    let next = !crate::meeting::microphone_muted();
    crate::meeting::set_microphone_muted(next);
    capsule.send(ControllerCommand::SetMicrophoneMuted(next));
    capsule.stir(tx);
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use super::*;
    use crate::rune_ui::meeting_capsules::Recording;
    use crate::rune_ui::meeting_capsules::metrics::{DOCK, MENU_BAR, WINDOW_MARGIN};

    fn noticed() -> Recording {
        Recording {
            id: "noticed".into(),
            title: "Design sync".into(),
            started: Instant::now(),
            automatic: true,
            warning: None,
        }
    }

    /// The open pill with its notice and foot, and a radar alert card beside
    /// it, fit the window with every switch lab on (#4161).
    #[test]
    fn the_open_pill_and_a_radar_card_fit_with_every_switch_on() {
        let noticed = noticed();
        for (pause, mute, radar) in [
            (true, true, true),
            (true, false, true),
            (true, true, false),
            (false, false, true),
        ] {
            let switches = room(pause, mute, radar);
            let open = super::super::panel::open_window_with(
                Some(&noticed),
                super::super::panel::LINK_FOOT,
                switches,
            );
            let labs = WindowLabs {
                radar,
                research: false,
            };
            let card = labs.radar_extra();
            let window = fixed_window_with(switches, labs);
            assert!(open.1 + card <= window.1, "{pause} {mute} {radar}");
            assert_eq!(window.0, RECORDING_WINDOW.0);
        }
    }

    /// With pause, mute, radar, and research all on, the fixed window still
    /// fits above the top margin (and the dock margin) of a 768 pt-tall work
    /// area, with every card inside it.
    #[test]
    fn every_capsule_lab_fits_a_768_point_tall_work_area() {
        let noticed = noticed();
        let switches = room(true, true, true);
        let labs = WindowLabs {
            radar: true,
            research: true,
        };
        let open = super::super::panel::open_window_with(
            Some(&noticed),
            super::super::panel::LINK_FOOT,
            switches,
        );
        let window = fixed_window_with(switches, labs);
        assert!(open.1 + labs.reserved_height() <= window.1 + 0.5);
        assert!(window.1 <= super::super::metrics::MAX_WINDOW_HEIGHT);
        assert!(
            window.1 + WINDOW_MARGIN + MENU_BAR <= 768.0,
            "top corner {window:?}"
        );
        assert!(
            window.1 + WINDOW_MARGIN + DOCK <= 768.0,
            "bottom corner {window:?}"
        );
        assert_eq!(window.0, RECORDING_WINDOW.0);
    }

    /// With the switch labs off, the window is the one it always was.
    #[test]
    fn the_window_is_unchanged_with_the_switch_labs_off() {
        assert_eq!(
            fixed_window_with(
                room(false, false, false),
                WindowLabs {
                    radar: false,
                    research: false,
                }
            ),
            RECORDING_WINDOW
        );
        assert_eq!(
            fixed_window_with(
                room(false, false, true),
                WindowLabs {
                    radar: true,
                    research: false,
                }
            ),
            RECORDING_WINDOW
        );
    }
}
