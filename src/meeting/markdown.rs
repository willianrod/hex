use std::fmt::Write as _;

use super::research::SavedResearch;
use super::transcript::LocalTime;
use super::{
    Chapter, Label, Labels, MeetingManifest, TranscriptEntry, coalesce_transcript, display_title,
    format_duration,
};

/// Renders already-coalesced `(label, start_ms, text)` turns as Markdown
/// blocks separated by blank lines.
pub fn render_turns_markdown<'a>(
    turns: impl IntoIterator<Item = (Label<'a>, u64, &'a str)>,
) -> String {
    turns
        .into_iter()
        .map(|(label, start_ms, text)| {
            format!(
                "**{label}** · {}\n{}",
                format_duration(start_ms),
                text.trim()
            )
        })
        .collect::<Vec<_>>()
        .join("\n\n")
}

/// Coalesces raw transcript entries and renders them as speaker-turn
/// Markdown, each turn under what `labels` calls it.
pub fn transcript_markdown_with(entries: &[TranscriptEntry], labels: Labels<'_>) -> String {
    let turns = coalesce_transcript(entries.iter().cloned());
    render_turns_markdown(
        turns
            .iter()
            .map(|turn| (labels.of(turn), turn.start_ms, turn.text.as_str())),
    )
}

/// Coalesces raw transcript entries for `manifest` and renders them as
/// speaker-turn Markdown under the meeting's own labels.
pub fn transcript_markdown(manifest: &MeetingManifest, entries: &[TranscriptEntry]) -> String {
    transcript_markdown_with(entries, manifest.labels())
}

/// Speaker-turn Markdown for a live, in-progress recording (always two-track
/// `You` / `Them`, never imported, and nobody named yet).
pub fn live_transcript_markdown(entries: &[TranscriptEntry]) -> String {
    transcript_markdown_with(entries, Labels::default())
}

/// One chapter as Markdown for copying: its name, its line, and its turns.
pub fn section_markdown(
    chapter: &Chapter,
    entries: &[TranscriptEntry],
    labels: Labels<'_>,
) -> String {
    let mut markdown = format!("## {}\n\n", chapter.title.trim());
    if !chapter.summary.trim().is_empty() {
        markdown.push_str(chapter.summary.trim());
        markdown.push_str("\n\n");
    }
    markdown.push_str(&transcript_markdown_with(entries, labels));
    markdown.trim_end().to_string()
}

/// One line of the meeting folder's own `transcript.md`:
/// `**mm:ss You**  text`.
pub(super) fn folder_line(labels: Labels<'_>, entry: &TranscriptEntry) -> String {
    format!(
        "**{} {}**  {}",
        format_duration(entry.start_ms),
        labels.of(entry),
        entry.text
    )
}

/// The saved research section for Markdown outputs, or `None` when there are
/// no saved entries. Entries stay in trigger order, each with its question,
/// time, answer, and any research sources.
pub(super) fn research_section(entries: &[SavedResearch]) -> Option<String> {
    if entries.is_empty() {
        return None;
    }
    let entries = entries
        .iter()
        .map(research_entry_markdown)
        .collect::<Vec<_>>()
        .join("\n\n");
    Some(format!("## Research\n\n{entries}"))
}

/// Appends the saved research section to a Markdown body, separated by blank
/// lines, and appends nothing when there are no saved entries.
pub(super) fn write_research_section(markdown: &mut String, entries: &[SavedResearch]) {
    if let Some(section) = research_section(entries) {
        let _ = write!(markdown, "\n{section}\n");
    }
}

fn research_entry_markdown(entry: &SavedResearch) -> String {
    let question = entry
        .question
        .as_deref()
        .map(single_line)
        .filter(|question| !question.is_empty())
        .unwrap_or_else(|| "Research".to_owned());
    let mut markdown = format!("### {question}\n\n");
    let _ = writeln!(
        markdown,
        "- **Time:** {}",
        super::clock(entry.created_at_ms)
    );
    let answer = entry.answer.trim();
    if !answer.is_empty() {
        markdown.push('\n');
        markdown.push_str(answer);
        markdown.push('\n');
    }
    if !entry.sources.is_empty() {
        markdown.push_str("\n**Sources:**\n\n");
        for source in &entry.sources {
            markdown.push_str("- ");
            markdown.push_str(&research_source_markdown(source));
            markdown.push('\n');
        }
    }
    markdown.trim_end().to_owned()
}

fn research_source_markdown(source: &super::research::ResearchSource) -> String {
    let label = single_line(&source.label());
    let label = super::notes_file::escape_link_text(&label);
    match source
        .link
        .as_deref()
        .map(str::trim)
        .filter(|link| !link.is_empty())
    {
        Some(link) => format!("[{label}]({})", escape_link_target(link)),
        None => label,
    }
}

fn single_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Percent-encodes only what breaks a Markdown link destination.
fn escape_link_target(link: &str) -> String {
    let mut escaped = String::with_capacity(link.len());
    for character in link.chars() {
        match character {
            '\\' | '(' | ')' | '<' | '>' => {
                let _ = write!(escaped, "%{:02X}", character as u32);
            }
            character if character.is_whitespace() || character.is_control() => {
                let mut buffer = [0; 4];
                for byte in character.encode_utf8(&mut buffer).bytes() {
                    let _ = write!(escaped, "%{byte:02X}");
                }
            }
            character => escaped.push(character),
        }
    }
    escaped
}

/// Updates the Hex-managed `## Research` section of a Hex-owned exported
/// Markdown document in place: replaces it, inserts it above `## Transcript`,
/// or removes it when there are no saved entries. Everything outside the
/// section is kept as it is. A non-owned caller must leave the file alone,
/// using [`apply_research_if_owned`].
pub(super) fn apply_research(markdown: &str, entries: &[SavedResearch]) -> String {
    let rendered = research_section(entries);
    let mut research_at = None;
    let mut after_research = None;
    let mut transcript_at = None;
    let mut offset = 0;
    for raw_line in markdown.split_inclusive('\n') {
        let line = raw_line.trim_end_matches(['\r', '\n']).trim_end();
        if research_at.is_none() && line == "## Research" {
            research_at = Some(offset);
        } else if research_at.is_some() && after_research.is_none() && line.starts_with("## ") {
            after_research = Some(offset);
        }
        // The transcript is always the final section of a Hex export, so its
        // heading ends the Research section even when an answer itself has
        // Markdown headings (including another `## Transcript` line).
        if line == "## Transcript" {
            transcript_at = Some(offset);
        }
        offset += raw_line.len();
    }
    if let Some(start) = research_at {
        let end = transcript_at
            .filter(|at| *at > start)
            .or(after_research)
            .unwrap_or(markdown.len());
        let before = &markdown[..start];
        let after = &markdown[end..];
        let mut output = String::with_capacity(before.len() + after.len() + 128);
        output.push_str(before);
        if let Some(section) = rendered {
            output.push_str(&section);
            if after.is_empty() {
                output.push('\n');
            } else {
                output.push_str("\n\n");
                output.push_str(after);
            }
        } else {
            output.push_str(after);
            if after.is_empty() {
                while output.ends_with("\n\n") {
                    output.pop();
                }
                if !output.is_empty() && !output.ends_with('\n') {
                    output.push('\n');
                }
            }
        }
        return output;
    }
    let Some(section) = rendered else {
        return markdown.to_owned();
    };
    let at = transcript_at.unwrap_or(markdown.len());
    let before = &markdown[..at];
    let after = &markdown[at..];
    let mut output = String::with_capacity(markdown.len() + section.len() + 4);
    output.push_str(before);
    if !before.is_empty() {
        if before.ends_with("\n\n") {
        } else if before.ends_with('\n') {
            output.push('\n');
        } else {
            output.push_str("\n\n");
        }
    }
    output.push_str(&section);
    if after.is_empty() {
        output.push('\n');
    } else {
        output.push_str("\n\n");
        output.push_str(after);
    }
    output
}

/// Applies saved research only while Hex still owns the exported file, so a
/// user-edited document keeps its own research section and bytes.
pub(super) fn apply_research_if_owned(
    markdown: &str,
    owned: bool,
    entries: &[SavedResearch],
) -> String {
    if owned {
        apply_research(markdown, entries)
    } else {
        markdown.to_owned()
    }
}

/// The full exported Markdown document for a meeting: title, metadata,
/// saved research, and `## Transcript` with coalesced speaker turns, under
/// YAML frontmatter with its tags while Labs › Meeting tags is on.
pub(super) fn render_document(manifest: &MeetingManifest, entries: &[TranscriptEntry]) -> String {
    let started = LocalTime::from_ms(manifest.created_at_ms);
    let mut markdown = format!("# {}\n\n", display_title(manifest).trim());
    markdown.push_str(&format!(
        "- **Date:** {}, {}\n",
        started.date(),
        started.clock()
    ));
    if let Some(duration) = manifest.duration_ms {
        markdown.push_str(&format!("- **Duration:** {}\n", format_duration(duration)));
    }
    if let Some(app) = &manifest.app {
        markdown.push_str(&format!("- **App:** {app}\n"));
    }
    if let Some(calendar) = &manifest.calendar {
        if calendar.title.trim() != manifest.title.trim() && !calendar.title.trim().is_empty() {
            markdown.push_str(&format!("- **Calendar:** {}\n", calendar.title.trim()));
        }
        let attendees = calendar
            .attendees
            .iter()
            .map(|name| name.trim())
            .filter(|name| !name.is_empty())
            .collect::<Vec<_>>();
        if !attendees.is_empty() {
            markdown.push_str(&format!("- **Attendees:** {}\n", attendees.join(", ")));
        }
    }
    markdown.push('\n');
    if let Some(research) = research_section(&manifest.saved_research) {
        markdown.push_str(&research);
        markdown.push_str("\n\n");
    }
    markdown.push_str("## Transcript\n\n");
    let body = transcript_markdown(manifest, entries);
    if body.is_empty() {
        markdown.push_str("_No speech was transcribed._\n");
    } else {
        markdown.push_str(&body);
        markdown.push_str("\n\n");
    }
    super::tags::with_frontmatter(markdown, manifest)
}

/// Parses the turns of an exported meeting Markdown file (`**You** · 01:02`
/// followed by the turn's text). `You` is the microphone and every other
/// heading, a name included, is remote speech. A name is not kept: the file
/// has no speaker table, so its lines come back unnamed.
#[cfg(any(debug_assertions, test))]
pub(super) fn entries_from_markdown(markdown: &str) -> Vec<TranscriptEntry> {
    let mut entries: Vec<TranscriptEntry> = Vec::new();
    let mut in_turn = false;
    for line in markdown.lines() {
        let header = line
            .strip_prefix("**")
            .and_then(|rest| rest.split_once("** · "))
            .and_then(|(label, clock)| {
                let (minutes, seconds) = clock.trim().split_once(':')?;
                let start_ms =
                    (minutes.parse::<u64>().ok()? * 60 + seconds.parse::<u64>().ok()?) * 1_000;
                Some((Label::heard_on(label), start_ms))
            });
        if let Some((source, start_ms)) = header {
            entries.push(TranscriptEntry::new(source, start_ms, start_ms, ""));
            in_turn = true;
        } else if line.starts_with('#') || line.starts_with(super::notes::NOTES_START) {
            in_turn = false;
        } else if in_turn
            && !line.trim().is_empty()
            && let Some(entry) = entries.last_mut()
        {
            if !entry.text.is_empty() {
                entry.text.push(' ');
            }
            entry.text.push_str(line.trim());
        }
    }
    entries.retain(|entry| !entry.text.is_empty());
    // Markdown has start times only: a turn lasts until the next one, or
    // about 150 words a minute for the last.
    let starts = entries
        .iter()
        .skip(1)
        .map(|entry| entry.start_ms)
        .collect::<Vec<_>>();
    for (index, entry) in entries.iter_mut().enumerate() {
        let spoken = entry.start_ms + entry.text.split_whitespace().count() as u64 * 400;
        entry.end_ms = starts
            .get(index)
            .map_or(spoken, |next| (*next).max(entry.start_ms));
    }
    entries
}

#[cfg(test)]
#[path = "markdown_tests.rs"]
mod tests;
