//! Rendering the research card beside the recording capsule or call-ended
//! notice: the interpreted question, live friendly progress, a streaming or
//! final answer with structured sources in one bounded scroll body, Copy and
//! copied feedback, Save and its Saving/Saved/Failed states, a clear failure
//! message, and the capsule's shared Close action.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use rune::{El, ScrollSpec, col, row, text};
use rune_kit::{Badge, BadgeVariant, ScrollBar as _};
use rune_theme_opencode::icons;

use super::super::super::controls::{CAPSULE, METRICS, Paint};
use super::super::Capsule;
use super::super::metrics::{RESEARCH_ANSWER_MAX_HEIGHT, RESEARCH_CARD_MAX_HEIGHT};
use super::super::panel::copied_hint;
use super::super::stack::{self, CardButtonState, CardEmphasis, HeaderWrap};
use crate::desktop::i18n::tr;
use crate::meeting::research::{
    CardStatus, Failure, Progress, SaveState, lab_enabled, normalized_question,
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
        Failure::NotRunning => tr(
            "OpenCode isn't running. Open it, then say your phrase or press your shortcut again to retry.",
        )
        .to_owned(),
        Failure::Outdated => tr(
            "OpenCode is out of date. Update it, then say your phrase or press your shortcut again to retry.",
        )
        .to_owned(),
        Failure::SessionFailed => tr(
            "Couldn't start the research session. Say your phrase or press your shortcut again to retry.",
        )
        .to_owned(),
        Failure::RequestFailed => tr(
            "The research request failed. Say your phrase or press your shortcut again to retry.",
        )
        .to_owned(),
        Failure::WorkspaceUnavailable => tr(
            "Hex couldn't open the research workspace. Check the folder in Meetings settings, then say your phrase or press your shortcut again to retry.",
        )
        .to_owned(),
        Failure::ModelFailed => tr(
            "The research model couldn't answer. Say your phrase or press your shortcut again to retry.",
        )
        .to_owned(),
        Failure::EmptyAnswer => tr(
            "The research agent returned no answer. Say your phrase or press your shortcut again to retry.",
        )
        .to_owned(),
        Failure::TimedOut => tr(
            "Research took too long and stopped. Say your phrase or press your shortcut again to retry.",
        )
        .to_owned(),
        Failure::SessionLost => tr(
            "The research session disappeared. Say your phrase or press your shortcut again to retry.",
        )
        .to_owned(),
        Failure::ReadOnlyUnverified => tr(
            "Hex couldn't confirm the research session is read-only, so it stopped. Say your phrase or press your shortcut again to retry.",
        )
        .to_owned(),
        Failure::Cancelled => tr(
            "Research was cancelled. Say your phrase or press your shortcut again to start over.",
        )
        .to_owned(),
    }
}

/// The saved state's one clear, localized failure message.
pub(super) fn save_failure_copy() -> String {
    tr("Couldn't save the research to this meeting. Try again.").to_owned()
}

/// The Save action's localized label for its state.
pub(super) fn save_label(state: SaveState) -> String {
    match state {
        SaveState::Ready => tr("Save"),
        SaveState::Failed => tr("Try again"),
        SaveState::Saving => tr("Saving…"),
        SaveState::Saved => tr("Saved"),
    }
    .to_owned()
}

fn close_button(p: Paint) -> El {
    super::super::auto_started::close_button(
        p,
        CAPSULE.close,
        "research-close",
        "research-close-icon",
        |c: &mut Capsule, tx: &mut rune::Tx| c.dismiss_research(tx),
    )
}

fn copy_button(p: Paint, enabled: bool) -> El {
    stack::card_button(
        p,
        "research-copy",
        tr("Copy"),
        CardEmphasis::Secondary,
        CardButtonState::from_enabled(enabled),
        |c, tx| c.copy_research(tx),
    )
}

fn save_button(p: Paint, label: String, emphasis: CardEmphasis, enabled: bool) -> El {
    stack::card_button(
        p,
        "research-save",
        &label,
        emphasis,
        CardButtonState::from_enabled(enabled),
        |c, tx| c.save_research(tx),
    )
}

/// The saved confirmation: a success-tinted status tag, not a disabled Save.
fn saved_tag(p: Paint) -> El {
    Badge::new(tr("Saved"))
        .variant(BadgeVariant::Success)
        .icon(&icons::CHECK)
        .standard()
        .build(p.k)
        .key("research-save")
}

/// Card body copy: description size and wrapping unbroken tokens anywhere.
/// Status copy is hidden because its surrounding role announces it; answer
/// text stays directly accessible.
fn body_text(
    p: Paint,
    key: &'static str,
    copy: String,
    color: rune::Color,
    a11y_hidden: bool,
) -> El {
    let text = text(copy)
        .key(key)
        .font(p.description())
        .color(color)
        .wrap_anywhere();
    if a11y_hidden {
        text.a11y_hidden()
    } else {
        text
    }
}

fn answer_scroll(p: Paint, content: El, stick_bottom: bool, user_scrolled: Arc<AtomicBool>) -> El {
    col()
        .key("research-answer-scroll")
        .w_full()
        .max_h(RESEARCH_ANSWER_MAX_HEIGHT)
        .shrink()
        .min_h(0.0)
        .scroll(ScrollSpec { stick_bottom })
        .on_scroll_offset(move |_| {
            if rune::scroll_watch_state().0 {
                user_scrolled.store(true, Ordering::Relaxed);
            }
        })
        // Mount the content on the viewport before the scroll bar wraps it.
        .child(content)
        .scroll_bar_styled(rune_kit::ScrollBarStyle::scroll_view(p.k))
}

/// Whether the active research card draws its Save action as the capsule's
/// Primary when no other stacked surface owns the accent.
pub(in crate::rune_ui::meeting_capsules) fn has_primary(capsule: &Capsule) -> bool {
    if !lab_enabled() || !capsule.shows_research_card() {
        return false;
    }
    let view = capsule.research.view();
    let Some(card) = view.card else {
        return false;
    };
    view.has_meeting && card.can_save()
}

/// Renders the active research card, if the lab is on and a card is shown,
/// with `emphasis` deciding whether its Save action may take the accent.
pub(in crate::rune_ui::meeting_capsules) fn card(
    p: Paint,
    capsule: &Capsule,
    emphasis: CardEmphasis,
) -> Option<El> {
    if !lab_enabled() {
        return None;
    }
    let view = capsule.research.view();
    let shown = view.card?;
    let copied = view.copied;
    let complete = shown.is_complete();
    let has_meeting = view.has_meeting;
    let mut content = col().key("research-answer-content").w_full().gap(4.0);
    let (dot, scrolling, stick_bottom) = match &shown.status {
        CardStatus::Working { progress, answer } => {
            let copy = progress_copy(*progress);
            content = content.child(
                col()
                    .key("research-status")
                    .role("status")
                    .label(copy.clone())
                    .child(body_text(p, "research-working", copy, p.muted(), true)),
            );
            let answer = answer.trim();
            let scrolling = !answer.is_empty();
            if scrolling {
                content = content.child(body_text(
                    p,
                    "research-answer",
                    answer.to_owned(),
                    p.text(),
                    false,
                ));
            }
            (p.accent(), scrolling, scrolling)
        }
        CardStatus::Complete {
            answer, sources, ..
        } => {
            content = content.child(body_text(
                p,
                "research-answer",
                answer.trim().to_owned(),
                p.text(),
                false,
            ));
            if !sources.is_empty() {
                content = content.child(crate::rune_ui::research_source::sources_group(
                    p,
                    sources,
                    crate::rune_ui::research_source::SourceGroup {
                        key: "research-sources".into(),
                        heading_key: "research-sources-heading".into(),
                        row_prefix: "research-source".into(),
                        min_height: METRICS.row_h_compact,
                        full_width: true,
                        no_window_drag: true,
                    },
                ));
            }
            (p.success(), true, false)
        }
        CardStatus::Failed(failure) => {
            let copy = failure_copy(*failure);
            content = content.child(
                col()
                    .key("research-status")
                    .role("status")
                    .label(copy.clone())
                    .child(body_text(p, "research-error", copy, p.danger(), true)),
            );
            (p.danger(), false, false)
        }
    };
    let body_content = if scrolling {
        answer_scroll(p, content, stick_bottom, capsule.research.scroll_flag())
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
    let save_error = (complete && shown.save == SaveState::Failed).then(|| {
        let copy = save_failure_copy();
        col()
            .key("research-save-error")
            .role("status")
            .label(copy.clone())
            .child(body_text(
                p,
                "research-save-error-text",
                copy,
                p.danger(),
                true,
            ))
    });
    let body = col()
        .key("research-body")
        .w_full()
        .shrink()
        .min_h(0.0)
        .gap(8.0)
        .child(header)
        .child(body_content)
        .children(save_error);
    let save_text = if complete && has_meeting {
        save_label(shown.save)
    } else {
        tr("Save").to_owned()
    };
    let save_enabled = has_meeting && shown.can_save();
    let saved = complete && has_meeting && shown.save == SaveState::Saved;
    let save_emphasis = if emphasis == CardEmphasis::Secondary
        || (complete && has_meeting && shown.save == SaveState::Saving)
    {
        CardEmphasis::Secondary
    } else {
        CardEmphasis::Primary
    };
    let actions = row()
        .key("research-actions")
        .w_full()
        .pt(2.0)
        .gap(4.0)
        .center_y()
        .justify_end()
        .flex_wrap()
        .child(close_button(p))
        .child(copy_button(p, complete))
        .children((!saved).then(|| save_button(p, save_text, save_emphasis, save_enabled)))
        .children(saved.then(|| saved_tag(p)));
    let action_block = col()
        .key("research-action-block")
        .w_full()
        .gap(4.0)
        .children(copied.then(|| {
            row()
                .key("research-copied-row")
                .w_full()
                .justify_end()
                .child(copied_hint(p, "research-copied"))
        }))
        .child(actions);
    let body = stack::card_body("research-card")
        .role("group")
        .label(tr("Meeting research"))
        .wheel_scrolls("research-answer-scroll")
        .max_h(RESEARCH_CARD_MAX_HEIGHT)
        .gap(8.0)
        .child(body)
        .child(action_block);
    Some(stack::card_shell(p, body))
}

#[cfg(test)]
mod tests {
    use super::super::test_support::{English, LANGUAGES};
    use super::*;

    const CASES: [(Failure, &str); 11] = [
        (
            Failure::NotRunning,
            "OpenCode isn't running. Open it, then say your phrase or press your shortcut again to retry.",
        ),
        (
            Failure::Outdated,
            "OpenCode is out of date. Update it, then say your phrase or press your shortcut again to retry.",
        ),
        (
            Failure::SessionFailed,
            "Couldn't start the research session. Say your phrase or press your shortcut again to retry.",
        ),
        (
            Failure::RequestFailed,
            "The research request failed. Say your phrase or press your shortcut again to retry.",
        ),
        (
            Failure::WorkspaceUnavailable,
            "Hex couldn't open the research workspace. Check the folder in Meetings settings, then say your phrase or press your shortcut again to retry.",
        ),
        (
            Failure::ModelFailed,
            "The research model couldn't answer. Say your phrase or press your shortcut again to retry.",
        ),
        (
            Failure::EmptyAnswer,
            "The research agent returned no answer. Say your phrase or press your shortcut again to retry.",
        ),
        (
            Failure::TimedOut,
            "Research took too long and stopped. Say your phrase or press your shortcut again to retry.",
        ),
        (
            Failure::SessionLost,
            "The research session disappeared. Say your phrase or press your shortcut again to retry.",
        ),
        (
            Failure::ReadOnlyUnverified,
            "Hex couldn't confirm the research session is read-only, so it stopped. Say your phrase or press your shortcut again to retry.",
        ),
        (
            Failure::Cancelled,
            "Research was cancelled. Say your phrase or press your shortcut again to start over.",
        ),
    ];

    #[test]
    fn every_failure_has_actionable_copy_with_close_as_the_way_back() {
        crate::desktop::i18n::apply(Some("en"));
        let _english = English;
        for (failure, expected) in CASES {
            let copy = failure_copy(failure);
            assert_eq!(copy, expected, "{failure:?}");
            assert!(
                copy.to_lowercase()
                    .contains("say your phrase or press your shortcut again"),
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
