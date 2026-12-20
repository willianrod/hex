//! Shared placement and shell for the cards stacked beside the recording
//! pill: Radar's alert card and the research card.

use rune::{Cursor, El, Tx, col};
use rune_kit::{Button, ButtonVariant};

use super::super::controls::{CAPSULE, Paint, PushSize};
use super::super::glass;
use super::metrics::CAPSULE_INSET;
use super::{Capsule, State};

/// Places a capsule's body in its window's corner, stacking any active
/// Labs › Meeting radar alert card and Meeting research card quietly
/// beside the recording pill.
pub(super) fn in_corner(capsule: &Capsule, body: El) -> El {
    let recording = matches!(capsule.drawn(), Some(State::Recording { .. }));
    let alert = recording
        .then(|| super::radar::card(glass::paint(true, capsule.scale.get()), capsule))
        .flatten();
    let research = recording
        .then(|| super::research::card(glass::paint(true, capsule.scale.get()), capsule))
        .flatten();
    let column = col()
        .key("capsule")
        .w_full()
        .h_full()
        .padding(CAPSULE_INSET);
    let column = if capsule.corner.is_right() {
        column.items_end()
    } else {
        column.items_start()
    };
    if capsule.corner.is_top() {
        column
            .justify_start()
            .gap(8.0)
            .child(body)
            .children(research)
            .children(alert)
    } else {
        column
            .justify_end()
            .gap(8.0)
            .children(alert)
            .children(research)
            .child(body)
    }
}

/// Dresses a card body in the capsule's card surface: plain base fill, border,
/// and overlay elevation, or the glass shell when that lab is on.
pub(super) fn card_shell(p: Paint, body: El) -> El {
    glass::dress(body, glass::Lift::Card, |mut body| {
        body = body.fill(p.k.c.bg_base).border(p.hair, p.k.c.border_base);
        for shadow in &p.k.elevation.overlay {
            body = body.box_shadow(*shadow);
        }
        body
    })
}

/// A small push button inside a stacked card (Radar or research), sized to
/// the capsule grammar and sharing the button's inset radius.
pub(super) fn card_button(
    p: Paint,
    key: &'static str,
    label: &str,
    primary: bool,
    on_press: impl Fn(&mut Capsule, &mut Tx) + 'static,
) -> El {
    Button::new(label)
        .variant(if primary {
            ButtonVariant::Contrast
        } else {
            ButtonVariant::Neutral
        })
        .build_small_push(p.k)
        .key(key)
        .radius(CAPSULE.inner(CAPSULE.button_inset))
        .cursor(Cursor::Pointer)
        .no_window_drag()
        .on_press(on_press)
}
