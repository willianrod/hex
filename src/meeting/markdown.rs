use std::fmt::Write as _;
use std::ops::Range;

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

/// Percent-encodes only what breaks a Markdown link destination, leaving
/// URL structure such as `:/?&=#` readable. This deliberately differs from
/// the notes file's `percent_encode`, which encodes a filesystem filename's
/// target completely (every byte outside RFC 3986 unreserved characters):
/// a source link is a URL, not a file name.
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

/// One line of an exported Markdown document, with its byte span including
/// the trailing line ending.
struct Line<'a> {
    text: &'a str,
    start: usize,
    end: usize,
}

/// The Hex-managed section boundaries of an exported Markdown document.
///
/// The transcript heading is confirmed by its generated body (a speaker-turn
/// heading or the no-speech marker), so a headline quoted inside an answer,
/// note, or turn is never mistaken for the section heading. Notes markers
/// shield their contents from heading scans too. A document whose transcript
/// does not use the generated body falls back to its first exact heading.
pub(super) struct ManagedSections<'a> {
    markdown: &'a str,
    lines: Vec<Line<'a>>,
    notes: Option<Range<usize>>,
    research: Option<usize>,
    transcript: Option<usize>,
}

impl<'a> ManagedSections<'a> {
    pub(super) fn parse(markdown: &'a str) -> Self {
        let mut lines = Vec::new();
        let mut offset = 0;
        for raw in markdown.split_inclusive('\n') {
            let text = raw.trim_end_matches(['\r', '\n']);
            lines.push(Line {
                text,
                start: offset,
                end: offset + raw.len(),
            });
            offset += raw.len();
        }
        let notes = notes_block(&lines);
        let transcript = transcript_heading(&lines, notes.as_ref());
        let research = research_heading(&lines, notes.as_ref(), transcript);
        Self {
            markdown,
            lines,
            notes,
            research,
            transcript,
        }
    }

    /// The span of Hex's notes block, between its paired markers.
    pub(super) fn notes_block(&self) -> Option<Range<usize>> {
        self.notes.clone()
    }

    /// The managed `## Research` heading byte offset, when present.
    pub(super) fn research_heading(&self) -> Option<usize> {
        self.research
    }

    /// The transcript heading byte offset, when present.
    pub(super) fn transcript_heading(&self) -> Option<usize> {
        self.transcript
    }

    /// Where a first notes block goes: above the managed Research section in
    /// a Hex-owned export, but never above a user-authored Research heading
    /// in an edited file without markers; both fall back to Transcript.
    pub(super) fn notes_insertion_offset(&self, owned: bool) -> Option<usize> {
        if owned {
            self.research.or(self.transcript)
        } else {
            self.transcript
        }
    }

    /// End of the managed Research section: the transcript heading after it,
    /// else the next level-two heading, else the end of the document.
    pub(super) fn research_end(&self) -> usize {
        let Some(start) = self.research else {
            return self.markdown.len();
        };
        if let Some(transcript) = self.transcript.filter(|at| *at > start) {
            return transcript;
        }
        self.lines
            .iter()
            .find(|line| line.start > start && line.text.starts_with("## "))
            .map_or(self.markdown.len(), |line| line.start)
    }
}

fn notes_block(lines: &[Line<'_>]) -> Option<Range<usize>> {
    let start = lines
        .iter()
        .position(|line| line.text.trim() == super::notes::NOTES_START)?;
    let end = lines
        .iter()
        .position(|line| line.text.trim() == super::notes::NOTES_END)?;
    (start < end).then(|| lines[start].start..lines[end].end)
}

fn inside(range: Option<&Range<usize>>, offset: usize) -> bool {
    range.is_some_and(|range| offset >= range.start && offset < range.end)
}

fn is_no_speech(line: &str) -> bool {
    line.trim() == "_No speech was transcribed._"
}

/// Whether a line is a generated speaker-turn heading (`**You** · 00:01`).
fn is_turn_heading(line: &str) -> bool {
    let Some(rest) = line.strip_prefix("**") else {
        return false;
    };
    let Some((label, clock)) = rest.split_once("** · ") else {
        return false;
    };
    if label.trim().is_empty() {
        return false;
    }
    let Some((minutes, seconds)) = clock.trim().split_once(':') else {
        return false;
    };
    !minutes.is_empty()
        && minutes.chars().all(|character| character.is_ascii_digit())
        && seconds.len() == 2
        && seconds.chars().all(|character| character.is_ascii_digit())
        && seconds.parse::<u32>().is_ok_and(|seconds| seconds < 60)
}

fn transcript_heading(lines: &[Line<'_>], notes: Option<&Range<usize>>) -> Option<usize> {
    let mut fallback = None;
    for (index, line) in lines.iter().enumerate() {
        if inside(notes, line.start) || line.text.trim_end() != "## Transcript" {
            continue;
        }
        fallback.get_or_insert(line.start);
        let generated_body = lines[index + 1..]
            .iter()
            .find(|next| !next.text.trim().is_empty())
            .is_some_and(|next| is_no_speech(next.text) || is_turn_heading(next.text));
        if generated_body {
            return Some(line.start);
        }
    }
    fallback
}

fn research_heading(
    lines: &[Line<'_>],
    notes: Option<&Range<usize>>,
    transcript: Option<usize>,
) -> Option<usize> {
    lines
        .iter()
        .find(|line| {
            !inside(notes, line.start)
                && transcript.is_none_or(|transcript| line.start < transcript)
                && line.text.trim_end() == "## Research"
        })
        .map(|line| line.start)
}

/// Updates the Hex-managed `## Research` section of a Hex-owned exported
/// Markdown document in place: replaces it, inserts it above `## Transcript`,
/// or removes it when there are no saved entries. Everything outside the
/// section is kept as it is. A non-owned caller must leave the file alone,
/// using [`apply_research_if_owned`].
pub(super) fn apply_research(markdown: &str, entries: &[SavedResearch]) -> String {
    let rendered = research_section(entries);
    let sections = ManagedSections::parse(markdown);
    if let Some(start) = sections.research_heading() {
        let end = sections.research_end();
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
    let at = sections.transcript_heading().unwrap_or(markdown.len());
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
    source: &super::write::markdown::RewriteSource<'_>,
    markdown: &str,
    entries: &[SavedResearch],
) -> String {
    if source.owned() {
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
