//! Bounded meeting context and instructions for a research request, and the
//! reply header the agent returns so the card can name the interpreted
//! question.

use std::path::Path;

use super::{Card, Failure, MeetingMetadata, Trigger};
use crate::dictation::voice_prompt::{trim_joining_end, words};
use crate::meeting::TranscriptEntry;

/// The default spoken research trigger phrase.
pub const DEFAULT_PHRASE: &str = "let me take a look";

/// How far back a research request includes transcript lines.
pub const CONTEXT_WINDOW_MS: u64 = 15 * 60 * 1000;

/// The newest part of the transcript marked as focus for the agent.
pub const FOCUS_WINDOW_MS: u64 = 60 * 1000;

/// Maximum transcript characters sent with one request.
pub const MAX_CONTEXT_CHARS: usize = 12_000;

/// Maximum characters kept from a single transcript line.
const MAX_ENTRY_CHARS: usize = 600;

/// Every word-aligned occurrence of `phrase` in `text`, each with the
/// explicit trailing question when words follow it in the same line.
pub(super) fn triggers_in_text(text: &str, phrase: &str) -> Vec<Trigger> {
    let phrase_words: Vec<String> = words(phrase).into_iter().map(|word| word.key).collect();
    if phrase_words.is_empty() {
        return Vec::new();
    }
    let text_words = words(text);
    if text_words.len() < phrase_words.len() {
        return Vec::new();
    }
    let mut triggers = Vec::new();
    let mut search_from = 0;
    while search_from + phrase_words.len() <= text_words.len() {
        let Some(found) = (search_from..=text_words.len() - phrase_words.len()).find(|&start| {
            phrase_words
                .iter()
                .zip(&text_words[start..start + phrase_words.len()])
                .all(|(phrase, word)| *phrase == word.key)
        }) else {
            break;
        };
        let last = &text_words[found + phrase_words.len() - 1];
        let after = text[last.end..].trim_start();
        let after = after
            .trim_start_matches([':', ',', ';', '–', '—', '-'])
            .trim_start();
        let question = if words(after).is_empty() {
            None
        } else {
            let question = trim_joining_end(after).trim();
            (!question.is_empty()).then(|| question.to_owned())
        };
        triggers.push(Trigger { question });
        search_from = found + phrase_words.len();
    }
    triggers
}

/// Splits a microphone transcript line at `phrase`, returning the explicit
/// trailing question when the phrase is followed by words in the same line.
/// Matching is word-aligned and ignores case, punctuation, and joining
/// apostrophes/hyphens.
pub fn trigger_in_text(text: &str, phrase: &str) -> Option<Trigger> {
    triggers_in_text(text, phrase).into_iter().next()
}

/// Parses a `Question:` header line, tolerating markdown headings, quotes,
/// emphasis (`**Question:**`, `**Question**:`), and case differences.
fn question_header(line: &str) -> Option<Option<String>> {
    let trimmed = line
        .trim()
        .trim_start_matches(|character: char| {
            matches!(character, '#' | '>' | '-' | '+' | '*' | '_') || character.is_whitespace()
        });
    if !trimmed
        .get(.."question".len())
        .is_some_and(|head| head.eq_ignore_ascii_case("question"))
    {
        return None;
    }
    let mut rest = trimmed["question".len()..].trim_start();
    rest = rest.trim_start_matches(['*', '_']).trim_start();
    let mut rest = rest.strip_prefix(':')?.trim();
    loop {
        let next = rest
            .trim_start_matches(['*', '_'])
            .trim_start()
            .trim_end_matches(['*', '_'])
            .trim()
            .trim_matches(['"', '“', '”', '\'', '`'])
            .trim();
        if next == rest {
            break;
        }
        rest = next;
    }
    Some((!rest.is_empty()).then(|| rest.to_owned()))
}

/// Parses the agent's reply into the interpreted question and answer.
/// The agent starts with a `Question:` line; replies without one keep their
/// whole text as the answer.
pub fn parse_reply(raw: &str) -> (Option<String>, String) {
    let mut question = None;
    let mut answer_lines = Vec::new();
    let mut found_header = false;
    for line in raw.lines() {
        if !found_header
            && let Some(parsed) = question_header(line)
        {
            found_header = true;
            question = parsed;
            continue;
        }
        answer_lines.push(line);
    }
    let answer = answer_lines.join("\n").trim().to_owned();
    (question, answer)
}

fn timestamp(ms: u64) -> String {
    let seconds = ms / 1_000;
    format!("{:02}:{:02}", seconds / 60, seconds % 60)
}

fn speaker(entry: &TranscriptEntry, metadata: &MeetingMetadata) -> String {
    match entry.source {
        crate::meeting::MeetingSource::Microphone => "You".to_owned(),
        crate::meeting::MeetingSource::System => entry
            .speaker
            .as_ref()
            .and_then(|id| metadata.speakers.display(id))
            .filter(|name| !name.trim().is_empty())
            .unwrap_or("Them")
            .to_owned(),
    }
}

fn truncated(text: &str) -> String {
    if text.chars().count() <= MAX_ENTRY_CHARS {
        return text.to_owned();
    }
    let mut out: String = text.chars().take(MAX_ENTRY_CHARS - 1).collect();
    out.push('…');
    out
}

/// The recent transcript lines in chronological order, bounded to
/// [`CONTEXT_WINDOW_MS`], [`MAX_CONTEXT_CHARS`], and newest-last; lines in
/// the final [`FOCUS_WINDOW_MS`] carry a `[FOCUS]` marker.
pub fn transcript_context(entries: &[TranscriptEntry], metadata: &MeetingMetadata) -> String {
    let latest_ms = entries.iter().map(|entry| entry.end_ms).max().unwrap_or(0);
    let window_start = latest_ms.saturating_sub(CONTEXT_WINDOW_MS);
    let focus_start = latest_ms.saturating_sub(FOCUS_WINDOW_MS);
    let mut lines: Vec<String> = entries
        .iter()
        .filter(|entry| entry.end_ms >= window_start && !entry.text.trim().is_empty())
        .map(|entry| {
            let focus = if entry.end_ms >= focus_start {
                "[FOCUS] "
            } else {
                ""
            };
            format!(
                "{focus}[{}] {}: {}",
                timestamp(entry.start_ms),
                speaker(entry, metadata),
                truncated(entry.text.trim())
            )
        })
        .collect();
    let mut kept = Vec::new();
    let mut chars = 0;
    for line in lines.drain(..).rev() {
        let line_chars = line.chars().count() + usize::from(!kept.is_empty());
        if !kept.is_empty() && chars + line_chars > MAX_CONTEXT_CHARS {
            break;
        }
        if kept.is_empty() && line_chars > MAX_CONTEXT_CHARS {
            let clipped: String = line.chars().take(MAX_CONTEXT_CHARS).collect();
            kept.push(clipped);
            break;
        }
        chars += line_chars;
        kept.push(line);
    }
    kept.reverse();
    kept.join("\n")
}

/// Builds the complete prompt for one research request.
pub fn build_prompt(
    metadata: &MeetingMetadata,
    entries: &[TranscriptEntry],
    explicit_question: Option<&str>,
) -> String {
    let mut prompt = String::from(
        "You are Hex's read-only meeting research assistant.\n\
         Research the question from the recent meeting transcript below.\n\n",
    );
    prompt.push_str("Meeting metadata:\n");
    prompt.push_str(&format!("- Title: {}\n", metadata.title.trim()));
    if let Some(app) = metadata
        .app
        .as_deref()
        .map(str::trim)
        .filter(|app| !app.is_empty())
    {
        prompt.push_str(&format!("- App: {app}\n"));
    }
    if let Some(event) = metadata
        .calendar_title
        .as_deref()
        .map(str::trim)
        .filter(|title| !title.is_empty())
    {
        prompt.push_str(&format!("- Calendar event: {event}\n"));
    }
    if !metadata.attendees.is_empty() {
        prompt.push_str(&format!("- Attendees: {}\n", metadata.attendees.join(", ")));
    }
    prompt.push('\n');
    match explicit_question.map(str::trim).filter(|q| !q.is_empty()) {
        Some(question) => {
            prompt.push_str(&format!("Question from the user: {question}\n"));
        }
        None => {
            prompt.push_str(
                "No question was stated. Identify the open question from the focus turns below.\n",
            );
        }
    }
    prompt.push_str(&format!(
        "\nInstructions:\n\
         - Answer in the same language as the meeting transcript{}.\n\
         - Use only read-only local workspace tools and read-only web tools. Never send messages, post comments, create issues, edit files, or take any other write action.\n\
         - Keep the answer concise and grounded in what you found.\n\
         - Start your reply with one line `Question: <the question you are answering>`, then give the answer.\n\n",
        metadata
            .transcript_language
            .as_deref()
            .map(str::trim)
            .filter(|language| !language.is_empty())
            .map_or_else(String::new, |language| format!(" ({language})")),
    ));
    prompt.push_str("Recent transcript (newest last; [FOCUS] marks the latest minute):\n");
    prompt.push_str(&transcript_context(entries, metadata));
    prompt.push('\n');
    prompt
}

/// Applies a completed reply to a card, keeping the explicit question when
/// the user stated one and otherwise using the agent's interpreted question.
pub fn apply_reply(
    card: &mut Card,
    explicit_question: Option<&str>,
    raw: &str,
) -> Result<(), Failure> {
    let (parsed_question, answer) = parse_reply(raw);
    let question = explicit_question
        .map(str::trim)
        .filter(|question| !question.is_empty())
        .map(str::to_owned)
        .or(parsed_question)
        .or_else(|| card.question.clone());
    card.question = question;
    if answer.trim().is_empty() {
        return Err(Failure::EmptyAnswer);
    }
    card.status = super::CardStatus::Complete { answer };
    Ok(())
}

/// Loads the meeting's metadata from its manifest, falling back to the title
/// the recording capsule knows while the manifest is being written.
pub fn load_metadata(meeting_id: &str, fallback_title: &str) -> MeetingMetadata {
    manifest_metadata(meeting_id).unwrap_or_else(|| MeetingMetadata {
        title: fallback_title.to_owned(),
        ..Default::default()
    })
}

/// Reads the meeting manifest metadata for a recording when it exists.
pub fn meeting_metadata(meeting_id: &str, fallback_title: &str) -> MeetingMetadata {
    load_metadata(meeting_id, fallback_title)
}

fn manifest_metadata(meeting_id: &str) -> Option<MeetingMetadata> {
    if meeting_id.is_empty() || meeting_id.contains('/') || meeting_id.contains('\\') {
        return None;
    }
    let root = crate::meeting::root().ok()?;
    metadata_from_manifest_file(&root.join(meeting_id).join("manifest.json"))
}

/// Reads a meeting manifest's metadata when available.
pub fn metadata_from_manifest_file(path: &Path) -> Option<MeetingMetadata> {
    let bytes = std::fs::read(path).ok()?;
    let manifest: crate::meeting::MeetingManifest = serde_json::from_slice(&bytes).ok()?;
    Some(MeetingMetadata::from_manifest(&manifest))
}
