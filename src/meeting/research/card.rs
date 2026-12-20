//! The research card's state: its interpreted question, friendly progress
//! activity, streaming answer, structured sources, and the readable Copy
//! payload. The controller owns transitions; the card overlay renders them.

use super::reply::parse_reply;
use super::request::Failure;

/// A friendly research activity, mapped to localized progress copy by the
/// card without exposing tool names, inputs, or logs.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Progress {
    #[default]
    Checking,
    ReadingWorkspace,
    SearchingWorkspace,
    SearchingWeb,
    ReadingWeb,
    WritingAnswer,
    Researching,
}

/// One structured **research source** from the trailing `Sources:` list.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ResearchSource {
    pub service: String,
    pub title: String,
    pub link: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CardStatus {
    Working {
        progress: Progress,
        answer: String,
    },
    Complete {
        answer: String,
        sources: Vec<ResearchSource>,
    },
    Failed(Failure),
}

/// The visible research card's content.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Card {
    pub question: Option<String>,
    pub status: CardStatus,
}

/// A stated research question, trimmed, or `None` when absent or blank.
pub(crate) fn normalized_question(question: Option<&str>) -> Option<&str> {
    question
        .map(str::trim)
        .filter(|question| !question.is_empty())
}

impl Card {
    pub(super) fn working(question: Option<String>) -> Self {
        Self {
            question,
            status: CardStatus::Working {
                progress: Progress::Checking,
                answer: String::new(),
            },
        }
    }

    /// Marks the card failed, discarding any partial streamed answer.
    pub(super) fn fail(&mut self, failure: Failure) {
        self.status = CardStatus::Failed(failure);
    }

    /// Updates the current friendly progress line while work is in flight.
    pub(super) fn apply_progress(&mut self, next: Progress) -> bool {
        match &mut self.status {
            CardStatus::Working { progress, .. } if *progress != next => {
                *progress = next;
                true
            }
            _ => false,
        }
    }

    /// Applies one streamed reply snapshot, keeping the explicit question
    /// when the user stated one and otherwise using the agent's interpreted
    /// question as soon as its `Question:` line arrives.
    pub(super) fn apply_stream(&mut self, explicit_question: Option<&str>, raw: &str) -> bool {
        if !matches!(self.status, CardStatus::Working { .. }) {
            return false;
        }
        let before = self.clone();
        let parsed = parse_reply(raw);
        self.question = normalized_question(explicit_question)
            .map(str::to_owned)
            .or(parsed.question)
            .or_else(|| self.question.clone());
        if let CardStatus::Working { answer, .. } = &mut self.status {
            *answer = parsed.answer;
        }
        *self != before
    }

    /// Applies a completed reply, keeping the explicit question when the
    /// user stated one and otherwise using the agent's interpreted question.
    pub(super) fn apply_reply(
        &mut self,
        explicit_question: Option<&str>,
        raw: &str,
    ) -> Result<(), Failure> {
        let parsed = parse_reply(raw);
        self.question = normalized_question(explicit_question)
            .map(str::to_owned)
            .or(parsed.question)
            .or_else(|| self.question.clone());
        if parsed.answer.trim().is_empty() {
            return Err(Failure::EmptyAnswer);
        }
        self.status = CardStatus::Complete {
            answer: parsed.answer,
            sources: parsed.sources,
        };
        Ok(())
    }

    /// The plain text Copy writes once the answer has completed: the
    /// interpreted question, final answer, and any sources. Copy is
    /// unavailable while work is running or after a failure.
    pub fn copy_text(&self) -> Option<String> {
        let CardStatus::Complete { answer, sources } = &self.status else {
            return None;
        };
        let answer = answer.trim();
        if answer.is_empty() {
            return None;
        }
        let mut text = String::new();
        if let Some(question) = normalized_question(self.question.as_deref()) {
            text.push_str("Question: ");
            text.push_str(question);
            text.push_str("\n\n");
        }
        text.push_str(answer);
        if !sources.is_empty() {
            text.push_str("\n\nSources:\n");
            for (index, source) in sources.iter().enumerate() {
                if index > 0 {
                    text.push('\n');
                }
                text.push_str("- ");
                if !source.service.trim().is_empty() {
                    text.push_str(source.service.trim());
                    text.push_str(": ");
                }
                text.push_str(source.title.trim());
                if let Some(link) = source.link.as_deref() {
                    text.push_str(" — ");
                    text.push_str(link);
                }
            }
        }
        Some(text)
    }
}
