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

/// Which surface owns the capsule's one Contrast/Primary action. A call-ended
/// notice's Stop leads over card actions, and a research card's Save leads
/// over a Radar alert's Open/Unmute; every other card action is neutral.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum AccentOwner {
    Body,
    Research,
    Radar,
    None,
}

impl AccentOwner {
    pub(super) fn for_stack(body_primary: bool, research_primary: bool, radar: bool) -> Self {
        if body_primary {
            Self::Body
        } else if research_primary {
            Self::Research
        } else if radar {
            Self::Radar
        } else {
            Self::None
        }
    }

    pub(super) fn research(self) -> CardEmphasis {
        if self == Self::Research {
            CardEmphasis::Primary
        } else {
            CardEmphasis::Secondary
        }
    }

    pub(super) fn radar(self) -> CardEmphasis {
        if self == Self::Radar {
            CardEmphasis::Primary
        } else {
            CardEmphasis::Secondary
        }
    }
}

/// How a card header wraps long words: Radar keeps word wrapping while the
/// research question breaks unbroken paths and URLs anywhere.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum HeaderWrap {
    Words,
    Anywhere,
}

/// Places a capsule's body in its window's corner, stacking any active
/// Labs › Meeting radar alert card and Meeting research card quietly beside
/// the recording pill or call-ended notice. `body_primary` declares whether
/// the body itself already draws a Contrast/Primary action, so the stack
/// gives the screen's one accent to exactly one surface.
pub(super) fn in_corner(p: Paint, capsule: &Capsule, body: Option<El>, body_primary: bool) -> El {
    let recording = capsule.shows_recording_pill();
    let research_primary = super::research::has_primary(capsule);
    let research_visible = capsule.shows_research_card() && capsule.research.shows_card();
    let alert_visible = recording && super::radar::shows(capsule);
    let accent = AccentOwner::for_stack(
        body.is_some() && body_primary,
        research_primary,
        alert_visible,
    );
    let alert = alert_visible
        .then(|| super::radar::card(p, capsule, accent.radar()))
        .flatten();
    let research = research_visible
        .then(|| super::research::card(p, capsule, accent.research()))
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
    let full = header.clone();
    let label = text(header)
        .key(header_key)
        .font(font)
        .color(p.text())
        .max_lines(2)
        .help_when_truncated(full);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stack_accent_ownership_prefers_notice_then_research_then_radar() {
        assert_eq!(AccentOwner::for_stack(true, true, true), AccentOwner::Body);
        assert_eq!(
            AccentOwner::for_stack(false, true, true),
            AccentOwner::Research
        );
        assert_eq!(
            AccentOwner::for_stack(false, false, true),
            AccentOwner::Radar
        );
        assert_eq!(
            AccentOwner::for_stack(false, false, false),
            AccentOwner::None
        );
        assert_eq!(AccentOwner::Body.research(), CardEmphasis::Secondary);
        assert_eq!(AccentOwner::Body.radar(), CardEmphasis::Secondary);
        assert_eq!(AccentOwner::Research.research(), CardEmphasis::Primary);
        assert_eq!(AccentOwner::Research.radar(), CardEmphasis::Secondary);
        assert_eq!(AccentOwner::Radar.research(), CardEmphasis::Secondary);
        assert_eq!(AccentOwner::Radar.radar(), CardEmphasis::Primary);
        assert_eq!(AccentOwner::None.research(), CardEmphasis::Secondary);
        assert_eq!(AccentOwner::None.radar(), CardEmphasis::Secondary);
    }
}
