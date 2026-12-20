//! Streaming answer extraction for the OpenCode research session: pick the
//! newest assistant answer, map tools to friendly progress, and ignore
//! intermediate tool-calls, errored messages, reasoning, and tool payloads.

use super::{
    AssistantMessage, AssistantMessages, Baseline, ContentKind, MessageFinish, WireModelRef,
};
use crate::meeting::research::{AgentUpdate, Answer, Failure, Progress};

fn message_text(message: &AssistantMessage) -> String {
    message
        .content
        .iter()
        .filter(|part| part.kind == ContentKind::Text)
        .filter_map(|part| part.text.as_deref())
        .filter(|text| !text.trim().is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

/// Maps an OpenCode tool name to a friendly progress activity. Unknown
/// tools fall back to a generic activity so no raw tool name reaches the UI.
pub(super) fn progress_for_tool(name: &str) -> Progress {
    match name.trim().to_ascii_lowercase().as_str() {
        "read" | "read_file" | "list" | "ls" => Progress::ReadingWorkspace,
        "glob" | "grep" | "search" | "find" | "search_files" => Progress::SearchingWorkspace,
        "websearch" | "web_search" | "search_web" => Progress::SearchingWeb,
        "webfetch" | "web_fetch" | "fetch" | "read_url" => Progress::ReadingWeb,
        _ => Progress::Researching,
    }
}

fn new_messages<'a>(
    messages: &'a AssistantMessages,
    baseline: &Baseline,
) -> Vec<&'a AssistantMessage> {
    let mut new: Vec<&AssistantMessage> = messages
        .data
        .iter()
        .filter(|message| baseline.is_new(message))
        .collect();
    new.sort_by_key(|message| message.time.created);
    new
}

fn is_errored(message: &AssistantMessage) -> bool {
    message.error.is_some() || message.finish == Some(MessageFinish::Error)
}

/// The newest new assistant message that carries answer text, excluding
/// tool-call intermediates and errored messages.
fn final_message<'a>(messages: &[&'a AssistantMessage]) -> Option<&'a AssistantMessage> {
    messages
        .iter()
        .copied()
        .rev()
        .find(|message| message.finish != Some(MessageFinish::ToolCalls) && !is_errored(message))
}

/// Accumulates the newest assistant reply and activity across polled message
/// snapshots, emitting only changed updates. Text from intermediate
/// `tool-calls` messages and all reasoning/tool payloads stay out of the card.
#[derive(Default)]
pub(super) struct StreamSnapshot {
    progress: Option<Progress>,
    raw: String,
}

impl StreamSnapshot {
    pub(super) fn observe(
        &mut self,
        messages: &AssistantMessages,
        baseline: &Baseline,
        on_update: &mut dyn FnMut(AgentUpdate),
    ) {
        let new = new_messages(messages, baseline);
        let mut progress = None;
        for message in &new {
            for part in &message.content {
                if part.kind == ContentKind::Tool
                    && let Some(name) = part.name.as_deref()
                    && !name.trim().is_empty()
                {
                    progress = Some(progress_for_tool(name));
                }
            }
        }
        let answer = final_message(&new)
            .map(message_text)
            .filter(|raw| !raw.trim().is_empty());
        let next_progress = answer
            .as_ref()
            .map(|_| Progress::WritingAnswer)
            .or(progress);
        if let Some(next) = next_progress
            && self.progress != Some(next)
        {
            self.progress = Some(next);
            on_update(AgentUpdate::Progress(next));
        }
        if let Some(raw) = answer
            && raw != self.raw
        {
            self.raw = raw.clone();
            on_update(AgentUpdate::Answer(raw));
        }
    }
}

pub(super) fn extract_answer(
    messages: &AssistantMessages,
    baseline: &Baseline,
) -> Result<Answer, Failure> {
    let new = new_messages(messages, baseline);
    if new.iter().any(|message| is_errored(message)) {
        return Err(Failure::ModelFailed);
    }
    let Some(message) = final_message(&new) else {
        return Err(Failure::EmptyAnswer);
    };
    let text = message_text(message);
    if text.trim().is_empty() {
        Err(Failure::EmptyAnswer)
    } else {
        Ok(Answer {
            text,
            model: message.model.as_ref().map(WireModelRef::model_ref),
        })
    }
}
