//! Shared placement, header, and shell for the cards stacked beside the
//! recording pill: Radar's alert card and the research card.

use rune::{Color, Cursor, El, TextStyle, Tx, col, row, text};
use rune_kit::{Button, ButtonVariant};

use super::super::controls::{CAPSULE, Paint, PushSize, status_dot};
use super::super::glass;
use super::Capsule;
use super::metrics::{CAPSULE_INSET, CARD_PAD, PANEL_RADIUS, PANEL_WIDTH};

/// Whether a stacked card's push button is the card's one accent action or a
/// neutral secondary action.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum CardEmphasis {
    Primary,
    Secondary,
}

/// How a card header wraps long words: Radar keeps word wrapping while the
/// research question breaks unbroken paths and URLs anywhere.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum HeaderWrap {
    Words,
    Anywhere,
}

/// Places a capsule's body in its window's corner, stacking any active
/// Labs › Meeting radar alert card and Meeting research card quietly
/// beside the recording pill or call-ended notice.
pub(super) fn in_corner(p: Paint, capsule: &Capsule, body: Option<El>) -> El {
    let recording = capsule.shows_recording_pill();
    let alert = recording.then(|| super::radar::card(p, capsule)).flatten();
    let research = capsule
        .shows_research_card()
        .then(|| super::research::card(p, capsule))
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
            .children(body)
            .children(research)
            .children(alert)
    } else {
        column
            .justify_end()
            .gap(8.0)
            .children(alert)
            .children(research)
            .children(body)
    }
}

/// The common surface of a stacked card body: width, padding, corner, and
/// pointer hit area. Callers add their own role, gap, and content.
pub(super) fn card_body(key: &'static str) -> El {
    col()
        .key(key)
        .w(PANEL_WIDTH)
        .padding(CARD_PAD)
        .radius(PANEL_RADIUS)
        .clip_rounded(PANEL_RADIUS)
        .hit()
}

/// The status dot and first text line shared by the stacked cards.
pub(super) fn card_header(
    p: Paint,
    row_key: &'static str,
    header_key: &'static str,
    dot: Color,
    header: String,
    font: TextStyle,
    wrap: HeaderWrap,
) -> El {
    let label = text(header)
        .key(header_key)
        .font(font)
        .color(p.text())
        .max_lines(2);
    let label = match wrap {
        HeaderWrap::Words => label.wrap(),
        HeaderWrap::Anywhere => label.wrap_anywhere(),
    };
    row()
        .key(row_key)
        .w_full()
        .gap(8.0)
        .center_y()
        .child(status_dot(dot))
        .child(label.grow(1.0).min_w(0.0).a11y_hidden())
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

/// Whether a stacked card's push button is interactive right now.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum CardButtonState {
    Enabled,
    Disabled,
}

impl CardButtonState {
    pub(super) fn from_enabled(enabled: bool) -> Self {
        if enabled {
            Self::Enabled
        } else {
            Self::Disabled
        }
    }

    fn enabled(self) -> bool {
        self == Self::Enabled
    }
}

/// A small push button inside a stacked card (Radar or research), sized to
/// the capsule grammar and sharing the button's inset radius.
pub(super) fn card_button(
    p: Paint,
    key: &'static str,
    label: &str,
    emphasis: CardEmphasis,
    state: CardButtonState,
    on_press: impl Fn(&mut Capsule, &mut Tx) + 'static,
) -> El {
    let variant = match emphasis {
        CardEmphasis::Primary => ButtonVariant::Contrast,
        CardEmphasis::Secondary => ButtonVariant::Neutral,
    };
    let enabled = state.enabled();
    Button::new(label)
        .variant(variant)
        .disabled(!enabled)
        .build_small_push(p.k)
        .key(key)
        .radius(CAPSULE.inner(CAPSULE.button_inset))
        .cursor(if enabled {
            Cursor::Pointer
        } else {
            Cursor::Default
        })
        .no_window_drag()
        .on_press(on_press)
}
