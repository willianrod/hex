//! Rendering the research card beside the recording capsule or call-ended
//! notice: the interpreted question, live friendly progress, a streaming or
//! final answer with structured sources in one bounded scroll body, Copy and
//! copied feedback, a clear failure message, and Close.

use rune::{Cursor, El, ScrollSpec, Tx, col, icon, row, text};
use rune_kit::ScrollBar as _;
use rune_theme_opencode::icons;

use super::super::super::controls::Paint;
use super::super::Capsule;
use super::super::metrics::RESEARCH_ANSWER_MAX_HEIGHT;
use super::super::panel::copied_hint;
use super::super::stack::{self, CardEmphasis, HeaderWrap};
use crate::desktop::i18n::{tr, tr_fill};
use crate::meeting::research::{
    CardStatus, Failure, Progress, ResearchSource, lab_enabled, normalized_question,
};

pub(super) fn progress_copy(progress: Progress) -> String {
    match progress {
        Progress::Checking => tr("Checking the meeting and workspace…").to_owned(),
        Progress::ReadingWorkspace => tr("Reading the workspace…").to_owned(),
        Progress::SearchingWorkspace => tr("Searching the workspace…").to_owned(),
        Progress::SearchingWeb => tr("Searching the web…").to_owned(),
        Progress::ReadingWeb => tr("Reading the web…").to_owned(),
        Progress::WritingAnswer => tr("Writing the answer…").to_owned(),
        Progress::Researching => tr("Researching…").to_owned(),
    }
}

pub(super) fn failure_copy(failure: Failure) -> String {
    match failure {
        Failure::NotRunning => {
            tr("OpenCode isn't running. Open it, then trigger research again.").to_owned()
        }
        Failure::Outdated => {
            tr("OpenCode 2 is out of date. Update it, then trigger research again.").to_owned()
        }
        Failure::SessionFailed => {
            tr("Couldn't start the research session. Trigger research again to retry.").to_owned()
        }
        Failure::RequestFailed => {
            tr("The research request failed. Trigger research again to retry.").to_owned()
        }
        Failure::WorkspaceUnavailable => tr(
            "The research workspace isn't available. Check the workspace, then trigger research again.",
        )
        .to_owned(),
        Failure::ModelFailed => {
            tr("The research model couldn't answer. Trigger research again to retry.").to_owned()
        }
        Failure::EmptyAnswer => {
            tr("The research agent returned no answer. Trigger research again to retry.")
                .to_owned()
        }
        Failure::TimedOut => {
            tr("Research took too long and stopped. Trigger research again to retry.").to_owned()
        }
        Failure::SessionLost => {
            tr("The research session disappeared. Trigger research again to retry.").to_owned()
        }
        Failure::ReadOnlyUnverified => tr(
            "Couldn't verify the research session is read-only. Trigger research again to retry.",
        )
        .to_owned(),
        Failure::Cancelled => {
            tr("Research was cancelled. Trigger research again to start over.").to_owned()
        }
    }
}

fn close_button(p: Paint) -> El {
    stack::card_button(
        p,
        "research-close",
        tr("Close"),
        CardEmphasis::Secondary,
        true,
        |c, tx| c.dismiss_research(tx),
    )
}

fn copy_button(p: Paint, enabled: bool) -> El {
    stack::card_button(
        p,
        "research-copy",
        tr("Copy"),
        CardEmphasis::Primary,
        enabled,
        |c, tx| c.copy_research(tx),
    )
}

/// Card body copy: description size, wrapping unbroken tokens anywhere, and
/// announced by the surrounding status label.
fn body_text(p: Paint, key: &'static str, copy: String, color: rune::Color) -> El {
    text(copy)
        .key(key)
        .font(p.description())
        .color(color)
        .wrap_anywhere()
        .a11y_hidden()
}

fn source_label(source: &ResearchSource) -> String {
    let service = source.service.trim();
    let title = source.title.trim();
    if service.is_empty() {
        title.to_owned()
    } else {
        format!("{service}: {title}")
    }
}

fn source_row(p: Paint, index: usize, source: &ResearchSource) -> El {
    let label = source_label(source);
    let mut row = row()
        .key(format!("research-source-{index}"))
        .w_full()
        .gap(4.0)
        .px(4.0)
        .py(2.0)
        .radius(p.k.radius.sm)
        .center_y();
    let linked = source.link.is_some();
    let label_el = text(label.clone())
        .key(format!("research-source-label-{index}"))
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
        let name = tr_fill("Open {} in browser", &label);
        row = row
            .role("link")
            .label(name)
            .focusable(true)
            .focus_ring(2., -2., p.k.c.border_focus)
            .cursor(Cursor::Pointer)
            .no_window_drag()
            .hover(p.k.c.hover)
            .press(p.k.c.pressed)
            .on_press(move |_: &mut Capsule, tx: &mut Tx| {
                let _ = tx.open_url(&link);
            });
    }
    let mut row = row.child(label_el);
    if linked {
        row = row.child(
            icon(&icons::OUTLINE_ARROW_UP_RIGHT, 12.0)
                .key(format!("research-source-cue-{index}"))
                .color(p.muted())
                .a11y_hidden(),
        );
    }
    row
}

fn sources_section(p: Paint, sources: &[ResearchSource]) -> El {
    let mut list = col()
        .key("research-sources")
        .role("group")
        .label(tr("Sources"))
        .w_full()
        .gap(2.0)
        .child(
            text(tr("Sources").to_owned())
                .key("research-sources-heading")
                .font(p.k.ty.small_medium)
                .color(p.muted())
                .a11y_hidden(),
        );
    for (index, source) in sources.iter().enumerate() {
        list = list.child(source_row(p, index, source));
    }
    list
}

fn answer_text(p: Paint, copy: String, color: rune::Color) -> El {
    text(copy)
        .key("research-answer")
        .font(p.description())
        .color(color)
        .wrap_anywhere()
}

fn answer_scroll(p: Paint, content: El) -> El {
    col()
        .key("research-answer-scroll")
        .w_full()
        .max_h(RESEARCH_ANSWER_MAX_HEIGHT)
        .shrink()
        .min_h(0.0)
        .scroll(ScrollSpec { stick_bottom: true })
        // Mount the content on the viewport before the scroll bar wraps it.
        .child(content)
        .scroll_bar_styled(rune_kit::ScrollBarStyle::scroll_view(p.k))
}

/// Renders the active research card, if the lab is on and a card is shown.
pub(in crate::rune_ui::meeting_capsules) fn card(p: Paint, capsule: &Capsule) -> Option<El> {
    if !lab_enabled() {
        return None;
    }
    let shown = capsule.research.card()?;
    let copied = capsule.research.copied();
    let complete = matches!(shown.status, CardStatus::Complete { .. });
    let mut content = col().key("research-answer-content").w_full().gap(4.0);
    let dot = match &shown.status {
        CardStatus::Working { progress, answer } => {
            let copy = progress_copy(*progress);
            content = content.child(
                col()
                    .key("research-status")
                    .role("status")
                    .label(copy.clone())
                    .child(body_text(p, "research-working", copy, p.muted())),
            );
            let answer = answer.trim();
            if !answer.is_empty() {
                content = content.child(answer_text(p, answer.to_owned(), p.text()));
            }
            p.accent()
        }
        CardStatus::Complete { answer, sources } => {
            content = content.child(answer_text(p, answer.trim().to_owned(), p.text()));
            if !sources.is_empty() {
                content = content.child(sources_section(p, sources));
            }
            p.success()
        }
        CardStatus::Failed(failure) => {
            let copy = failure_copy(*failure);
            content = content.child(
                col()
                    .key("research-status")
                    .role("status")
                    .label(copy.clone())
                    .child(body_text(p, "research-error", copy, p.danger())),
            );
            p.danger()
        }
    };
    let scrolling = match &shown.status {
        CardStatus::Complete { .. } => true,
        CardStatus::Working { answer, .. } => !answer.trim().is_empty(),
        CardStatus::Failed(_) => false,
    };
    let body_content = if scrolling {
        answer_scroll(p, content)
    } else {
        content
    };
    let question = normalized_question(shown.question.as_deref()).map(str::to_owned);
    let header_text = question
        .clone()
        .unwrap_or_else(|| tr("Research").to_owned());
    let header = stack::card_header(
        p,
        "research-question-row",
        "research-question",
        dot,
        header_text.clone(),
        p.strong(),
        HeaderWrap::Anywhere,
    )
    .role("heading")
    .level(3)
    .label(header_text);
    let body = col()
        .key("research-body")
        .w_full()
        .gap(8.0)
        .child(header)
        .child(body_content);
    let actions = row()
        .key("research-actions")
        .w_full()
        .pt(2.0)
        .gap(8.0)
        .center_y()
        .justify_end()
        .children(copied.then(|| copied_hint(p, "research-copied")))
        .child(close_button(p))
        .child(copy_button(p, complete));
    let body = stack::card_body("research-card")
        .role("group")
        .label(tr("Meeting research"))
        .wheel_scrolls("research-answer-scroll")
        .gap(8.0)
        .child(body)
        .child(actions);
    Some(stack::card_shell(p, body))
}

#[cfg(test)]
mod tests {
    use super::*;

    const CASES: [(Failure, &str); 11] = [
        (
            Failure::NotRunning,
            "OpenCode isn't running. Open it, then trigger research again.",
        ),
        (
            Failure::Outdated,
            "OpenCode 2 is out of date. Update it, then trigger research again.",
        ),
        (
            Failure::SessionFailed,
            "Couldn't start the research session. Trigger research again to retry.",
        ),
        (
            Failure::RequestFailed,
            "The research request failed. Trigger research again to retry.",
        ),
        (
            Failure::WorkspaceUnavailable,
            "The research workspace isn't available. Check the workspace, then trigger research again.",
        ),
        (
            Failure::ModelFailed,
            "The research model couldn't answer. Trigger research again to retry.",
        ),
        (
            Failure::EmptyAnswer,
            "The research agent returned no answer. Trigger research again to retry.",
        ),
        (
            Failure::TimedOut,
            "Research took too long and stopped. Trigger research again to retry.",
        ),
        (
            Failure::SessionLost,
            "The research session disappeared. Trigger research again to retry.",
        ),
        (
            Failure::ReadOnlyUnverified,
            "Couldn't verify the research session is read-only. Trigger research again to retry.",
        ),
        (
            Failure::Cancelled,
            "Research was cancelled. Trigger research again to start over.",
        ),
    ];

    const LANGUAGES: [&str; 12] = [
        "pl", "zh", "zh-Hant", "ja", "de", "es", "uk", "pt", "fr", "ru", "hu", "tr",
    ];

    struct English;

    impl Drop for English {
        fn drop(&mut self) {
            crate::desktop::i18n::apply(Some("en"));
        }
    }

    #[test]
    fn every_failure_has_actionable_copy_with_close_as_the_way_back() {
        crate::desktop::i18n::apply(Some("en"));
        let _english = English;
        for (failure, expected) in CASES {
            let copy = failure_copy(failure);
            assert_eq!(copy, expected, "{failure:?}");
            assert!(
                copy.to_lowercase().contains("trigger research again"),
                "{failure:?}: {copy}"
            );
            assert!(
                copy.ends_with('.') && copy.matches('.').count() >= 2,
                "{failure:?}: {copy}"
            );
        }
        let mut copies: Vec<String> = CASES
            .into_iter()
            .map(|(failure, _)| failure_copy(failure))
            .collect();
        copies.sort();
        copies.dedup();
        assert_eq!(copies.len(), CASES.len(), "each failure reads differently");
    }

    #[test]
    fn every_failure_copy_has_every_language_and_two_sentences() {
        for language in LANGUAGES {
            let _english = English;
            crate::desktop::i18n::apply(Some(language));
            for (failure, source) in CASES {
                let copy = failure_copy(failure);
                assert!(!copy.is_empty(), "{language} {failure:?}");
                if language != "en" {
                    assert_ne!(copy, source, "{language} {failure:?} fell back to English");
                }
                assert!(
                    copy.ends_with('.') || copy.ends_with('。'),
                    "{language} {failure:?} missing final punctuation: {copy}"
                );
                let endings = copy
                    .chars()
                    .filter(|character| matches!(character, '.' | '。'))
                    .count();
                assert!(
                    endings >= 2,
                    "{language} {failure:?} needs a recovery sentence: {copy}"
                );
                assert!(
                    copy.chars().count() <= 220,
                    "{language} {failure:?} is {} chars: {copy}",
                    copy.chars().count()
                );
                assert!(source.ends_with('.'), "{source}");
            }
        }
    }
}
