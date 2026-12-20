//! Rendering the research card beside the recording capsule or call-ended
//! notice: the interpreted question, a working state or final answer, a
//! clear failure message, and Close.

use rune::{El, ScrollSpec, col, row, text};
use rune_kit::ScrollBar as _;

use super::super::super::controls::Paint;
use super::super::Capsule;
use super::super::metrics::RESEARCH_ANSWER_MAX_HEIGHT;
use super::super::stack::{self, CardEmphasis};
use crate::desktop::i18n::tr;
use crate::meeting::research::{CardStatus, Failure, lab_enabled};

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
        |c, tx| c.dismiss_research(tx),
    )
}

/// Joins the question and the status announcement without double punctuation.
fn status_label(question: &str, body: &str) -> String {
    let question = question.trim();
    let body = body.trim();
    if question.is_empty() {
        return body.to_owned();
    }
    let ends_sentence = question
        .chars()
        .last()
        .is_some_and(|character| matches!(character, '.' | '!' | '?' | '…'));
    if ends_sentence {
        format!("{question} {body}")
    } else {
        format!("{question}. {body}")
    }
}

/// Renders the active research card, if the lab is on and a card is shown.
pub(in crate::rune_ui::meeting_capsules) fn card(p: Paint, capsule: &Capsule) -> Option<El> {
    if !lab_enabled() {
        return None;
    }
    let shown = capsule.research.card()?;
    let (dot, body, body_label) = match &shown.status {
        CardStatus::Working => {
            let copy = tr("Checking the meeting and workspace…").to_owned();
            let el = text(copy.clone())
                .key("research-working")
                .font(p.description())
                .color(p.muted())
                .wrap_anywhere()
                .a11y_hidden();
            (p.accent(), el, copy)
        }
        CardStatus::Complete { answer } => {
            let answer = answer.trim().to_owned();
            let copy = answer.clone();
            let el = col()
                .key("research-answer-scroll")
                .w_full()
                .max_h(RESEARCH_ANSWER_MAX_HEIGHT)
                .shrink()
                .min_h(0.0)
                .scroll(ScrollSpec {
                    stick_bottom: false,
                })
                .scroll_bar_styled(rune_kit::ScrollBarStyle::scroll_view(p.k))
                .child(
                    text(answer)
                        .key("research-answer")
                        .font(p.description())
                        .color(p.text())
                        .wrap_anywhere()
                        .a11y_hidden(),
                );
            (p.success(), el, copy)
        }
        CardStatus::Failed(failure) => {
            let copy = failure_copy(*failure);
            let el = text(copy.clone())
                .key("research-error")
                .font(p.description())
                .color(p.danger())
                .wrap_anywhere()
                .a11y_hidden();
            (p.danger(), el, copy)
        }
    };
    let question = shown
        .question
        .as_deref()
        .map(str::trim)
        .filter(|question| !question.is_empty())
        .map(str::to_owned);
    let header = question
        .clone()
        .unwrap_or_else(|| tr("Research").to_owned());
    let label = match &question {
        Some(question) => status_label(question, &body_label),
        None => body_label.clone(),
    };
    let header = stack::card_header(p, "research-question-row", "research-question", dot, header);
    let body = col()
        .key("research-body")
        .role("status")
        .label(label)
        .w_full()
        .gap(8.0)
        .child(header)
        .child(body);
    let actions = row()
        .key("research-actions")
        .w_full()
        .pt(2.0)
        .gap(6.0)
        .justify_end()
        .child(close_button(p));
    let body = stack::card_body("research-card")
        .role("group")
        .label(tr("Meeting research"))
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
