//! The research card's state: its interpreted question, friendly progress
//! activity, streaming answer, structured sources, and Save action states
//! (Ready, Saving, Saved, Failed), plus the readable Copy payload. The
//! controller owns transitions; the card overlay renders them.

use super::reply::{SOURCE_BULLET, SOURCE_LINK_SEPARATOR, format_copy, parse_reply};
use super::request::{Answer, Failure, ModelRef};
use serde::{Deserialize, Serialize};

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
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct ResearchSource {
    pub service: String,
    pub title: String,
    pub link: Option<String>,
}

impl ResearchSource {
    /// The readable label shared by the card and the Copy payload.
    pub fn label(&self) -> String {
        let service = self.service.trim();
        let title = self.title.trim();
        if service.is_empty() {
            title.to_owned()
        } else {
            format!("{service}: {title}")
        }
    }

    /// The line Copy writes for this source under `Sources:`, matching the
    /// agent wire format the reply parser accepts.
    pub fn copy_line(&self) -> String {
        let label = self.label();
        match self.link.as_deref() {
            Some(link) => format!("{SOURCE_BULLET}{label}{SOURCE_LINK_SEPARATOR}{link}"),
            None => format!("{SOURCE_BULLET}{label}"),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CardStatus {
    Working {
        progress: Progress,
        answer: String,
    },
    Complete {
        answer: String,
        /// The answering model reference OpenCode reported, retained so a
        /// later Save can record it with the answer.
        model: Option<ModelRef>,
        sources: Vec<ResearchSource>,
    },
    Failed(Failure),
}

/// The Save action's state on a completed research card. Only completed
/// answers can be saved; a failed save marks the card Failed so the error
/// shows and Save can retry.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum SaveState {
    #[default]
    Ready,
    Saving,
    Saved,
    Failed,
}

/// The visible research card's content.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Card {
    pub question: Option<String>,
    pub status: CardStatus,
    pub save: SaveState,
}

/// A stated research question, trimmed, or `None` when absent or blank.
pub(crate) fn normalized_question(question: Option<&str>) -> Option<&str> {
    question
        .map(str::trim)
        .filter(|question| !question.is_empty())
}

/// Resolves the card's question header: the user's explicit question wins,
/// then the agent's newest interpreted `Question:` line, then the current
/// question while the answer header is absent.
fn resolve_question(
    explicit_question: Option<&str>,
    parsed_question: Option<String>,
    current: Option<&str>,
) -> Option<String> {
    normalized_question(explicit_question)
        .map(str::to_owned)
        .or(parsed_question)
        .or_else(|| current.map(str::to_owned))
}

impl Card {
    pub(super) fn working(question: Option<String>) -> Self {
        Self {
            question,
            status: CardStatus::Working {
                progress: Progress::Checking,
                answer: String::new(),
            },
            save: SaveState::Ready,
        }
    }

    /// Whether the answer has completed and Copy is available.
    pub fn is_complete(&self) -> bool {
        matches!(self.status, CardStatus::Complete { .. })
    }

    /// Whether Save can start a new save of this completed answer: unsaved
    /// (Ready) or retryable after a failed save (Failed).
    pub fn can_save(&self) -> bool {
        self.is_complete() && matches!(self.save, SaveState::Ready | SaveState::Failed)
    }

    /// Transitions a savable completed card to Saving; false when it is
    /// incomplete, already saving, or already saved.
    pub(super) fn begin_save(&mut self) -> bool {
        if !self.can_save() {
            return false;
        }
        self.save = SaveState::Saving;
        true
    }

    /// Resolves an in-flight save to Saved or Failed; false when the card is
    /// no longer a completed, saving card (replaced, dismissed, or cleared).
    pub(super) fn finish_save(&mut self, succeeded: bool) -> bool {
        if !self.is_complete() || self.save != SaveState::Saving {
            return false;
        }
        self.save = if succeeded {
            SaveState::Saved
        } else {
            SaveState::Failed
        };
        true
    }

    /// Marks a completed card Failed when a save is refused before it starts,
    /// so the card shows the retryable error. Leaving an already Failed,
    /// Saving, Saved, or incomplete card unchanged returns false.
    pub(super) fn fail_save(&mut self) -> bool {
        if !self.can_save() || self.save == SaveState::Failed {
            return false;
        }
        self.save = SaveState::Failed;
        true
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
        let parsed = parse_reply(raw);
        let question =
            resolve_question(explicit_question, parsed.question, self.question.as_deref());
        let mut changed = false;
        if self.question != question {
            self.question = question;
            changed = true;
        }
        if let CardStatus::Working { answer, .. } = &mut self.status
            && *answer != parsed.answer
        {
            *answer = parsed.answer;
            changed = true;
        }
        changed
    }

    /// Applies a completed reply, keeping the explicit question when the
    /// user stated one and otherwise using the agent's interpreted question.
    pub(super) fn apply_reply(
        &mut self,
        explicit_question: Option<&str>,
        reply: Answer,
    ) -> Result<(), Failure> {
        let parsed = parse_reply(&reply.text);
        self.question =
            resolve_question(explicit_question, parsed.question, self.question.as_deref());
        if parsed.answer.trim().is_empty() {
            return Err(Failure::EmptyAnswer);
        }
        self.status = CardStatus::Complete {
            answer: parsed.answer,
            model: reply.model,
            sources: parsed.sources,
        };
        self.save = SaveState::Ready;
        Ok(())
    }

    /// A completed answer as saved research, with the meeting record fields.
    /// `created_at_ms` is the card's trigger timestamp, so the manifest keeps
    /// trigger order even when saves finish out of order.
    pub(super) fn saved_research(
        &self,
        session: &super::SessionId,
        created_at_ms: u64,
    ) -> Option<super::SavedResearch> {
        let CardStatus::Complete {
            answer,
            model,
            sources,
        } = &self.status
        else {
            return None;
        };
        let answer = answer.trim();
        if answer.is_empty() {
            return None;
        }
        Some(super::SavedResearch {
            question: normalized_question(self.question.as_deref()).map(str::to_owned),
            answer: answer.to_owned(),
            sources: sources.clone(),
            created_at_ms,
            model: model.as_ref().map(ToString::to_string),
            session_id: session.as_str().to_owned(),
        })
    }

    /// The plain text Copy writes once the answer has completed: the
    /// interpreted question, final answer, and any sources. Copy is
    /// unavailable while work is running or after a failure.
    pub fn copy_text(&self) -> Option<String> {
        let CardStatus::Complete {
            answer, sources, ..
        } = &self.status
        else {
            return None;
        };
        let answer = answer.trim();
        if answer.is_empty() {
            return None;
        }
        Some(format_copy(self.question.as_deref(), answer, sources))
    }
}
