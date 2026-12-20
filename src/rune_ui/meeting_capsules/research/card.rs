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

fn failure_copy(failure: Failure) -> String {
    match failure {
        Failure::NotRunning => tr("OpenCode isn't running").to_owned(),
        Failure::Outdated => tr("Update OpenCode 2 to use meeting research").to_owned(),
        Failure::SessionFailed => tr("Couldn't start the research session").to_owned(),
        Failure::RequestFailed => tr("The research request failed").to_owned(),
        Failure::WorkspaceUnavailable => tr("The research workspace isn't available").to_owned(),
        Failure::ModelFailed => tr("The research model couldn't answer").to_owned(),
        Failure::EmptyAnswer => tr("The research agent returned no answer").to_owned(),
        Failure::TimedOut => tr("Research took too long and stopped").to_owned(),
        Failure::SessionLost => tr("The research session disappeared").to_owned(),
        Failure::ReadOnlyUnverified => {
            tr("Couldn't verify the research session is read-only").to_owned()
        }
        Failure::Cancelled => tr("Research was cancelled").to_owned(),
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
    let (fallback, dot, body, body_label) = match &shown.status {
        CardStatus::Working => {
            let copy = tr("Checking the meeting and workspace…").to_owned();
            let el = text(copy.clone())
                .key("research-working")
                .font(p.description())
                .color(p.muted())
                .wrap()
                .a11y_hidden();
            (tr("Researching…"), p.accent(), el, copy)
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
                        .wrap()
                        .a11y_hidden(),
                );
            (tr("Research"), p.success(), el, copy)
        }
        CardStatus::Failed(failure) => {
            let copy = failure_copy(*failure);
            let el = text(copy.clone())
                .key("research-error")
                .font(p.description())
                .color(p.danger())
                .wrap()
                .a11y_hidden();
            (tr("Research"), p.danger(), el, copy)
        }
    };
    let question = shown
        .question
        .as_deref()
        .map(str::trim)
        .filter(|question| !question.is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| fallback.to_owned());
    let label = status_label(&question, &body_label);
    let header = stack::card_header(
        p,
        "research-question-row",
        "research-question",
        dot,
        question,
    );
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
