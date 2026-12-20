//! One structured research source row shared by the research card and the
//! Meetings detail: readable service/title label with a clickable link row
//! only when the source carries an http(s) link, opening it through Hex's
//! existing browser path on press.

use rune::{Cursor, El, TxHandler, icon, row, text};
use rune_theme_opencode::icons;

use super::controls::Paint;
use crate::desktop::i18n::{tr_fill, tr_named};
use crate::meeting::research::ResearchSource;

/// Keys and layout values kept by each surface so the row fits its own
/// layout without changing either surface's spacing or a11y keys.
pub(in crate::rune_ui) struct SourceRow {
    pub key: String,
    pub label_key: String,
    pub cue_key: String,
    pub min_height: f32,
    pub no_window_drag: bool,
}

/// Draws one research source row. The label stays directly readable for a
/// plain source; a linked source hides the inner label in favor of the row's
/// `link` role name and arrow cue.
pub(in crate::rune_ui) fn source_row(p: Paint, source: &ResearchSource, spec: SourceRow) -> El {
    let label = source.label();
    let linked = source.link.is_some();
    let mut row = row()
        .key(spec.key)
        .w_full()
        .min_h(spec.min_height)
        .gap(4.0)
        .px(4.0)
        .radius(p.k.radius.sm)
        .center_y();
    if spec.no_window_drag {
        row = row.no_window_drag();
    }
    let label_el = text(label.clone())
        .key(spec.label_key)
        .font(p.description())
        .color(p.text())
        .wrap_anywhere()
        .grow(1.0)
        .shrink()
        .min_w(0.0);
    let label_el = if linked {
        label_el.a11y_hidden()
    } else {
        label_el
    };
    if let Some(link) = source.link.clone() {
        let service = source.service.trim();
        let title = source.title.trim();
        let accessible = if !service.is_empty() && !title.is_empty() {
            tr_named(
                "Open {title} from {service} in browser",
                &[("title", title), ("service", service)],
            )
        } else {
            tr_fill("Open {} in browser", &label)
        };
        row = row
            .role("link")
            .label(accessible)
            .focusable(true)
            .press_on_return()
            .focus_ring(2., -2., p.k.c.border_focus)
            .cursor(Cursor::Pointer)
            .hover(p.k.c.hover)
            .press(p.k.c.pressed)
            .on_press(TxHandler::any(move |tx| {
                let _ = tx.open_url(&link);
            }));
    }
    let mut row = row.child(label_el);
    if linked {
        row = row.child(
            icon(&icons::OUTLINE_ARROW_UP_RIGHT, 12.0)
                .key(spec.cue_key)
                .color(p.muted())
                .a11y_hidden(),
        );
    }
    row
}
