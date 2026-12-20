//! Markdown export and rewrite coverage for saved research.

use std::fs;
use std::path::PathBuf;

use super::super::notes::{
    InProgress, NOTES_END, NOTES_START, publish_notes, rewrite_export_transcript,
};
use super::super::*;
use super::{apply_research, render_document};
use crate::meeting::MeetingNotes;
use crate::meeting::research::fixtures;
use crate::meeting::research::{ResearchSource, SavedResearch};

fn temp(name: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "hex-meeting-markdown-{name}-{}-{}",
        std::process::id(),
        crate::desktop::events::now_ms()
    ));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).unwrap();
    path
}

fn saved(
    question: Option<&str>,
    answer: &str,
    created_at_ms: u64,
    sources: Vec<ResearchSource>,
) -> SavedResearch {
    fixtures::saved(
        question,
        answer,
        created_at_ms,
        sources,
        Some("example/model"),
        "ses_fixture",
    )
}

fn sample_research() -> Vec<SavedResearch> {
    vec![
        saved(
            Some("Which launch plan did we choose?"),
            "The annual plan for the example workspace.",
            1_760_000_010_000,
            vec![
                fixtures::source(
                    "Confluence",
                    "Launch plan",
                    Some("https://example.com/launch"),
                ),
                fixtures::source("Workspace", "docs/launch.md", None),
            ],
        ),
        saved(
            Some("Who owns the billing handoff?"),
            "The billing team confirms the renewal date.",
            1_760_000_020_000,
            vec![fixtures::source(
                "GitHub",
                "Issue #42",
                Some("https://example.com/issues/42"),
            )],
        ),
    ]
}

fn entries() -> Vec<TranscriptEntry> {
    vec![TranscriptEntry {
        source: MeetingSource::Microphone,
        start_ms: 1_000,
        end_ms: 2_000,
        text: "Hello team.".into(),
        speaker: None,
    }]
}

fn notes() -> MeetingNotes {
    MeetingNotes {
        title: "Design sync".into(),
        summary: "They agreed to ship on Friday.".into(),
        ..Default::default()
    }
}

/// A finished meeting with a Hex-owned exported Markdown file. With
/// `initial_with_research` clear, the file starts as the old renderer wrote
/// it without a Research section while the manifest already has saved
/// research.
fn owned_meeting(
    name: &str,
    saved_research: Vec<SavedResearch>,
    initial_with_research: bool,
) -> (
    PathBuf,
    PathBuf,
    PathBuf,
    MeetingManifest,
    Vec<TranscriptEntry>,
) {
    let base = temp(name);
    let id = format!("markdown-{name}-{}", std::process::id());
    let directory = base.join(&id);
    fs::create_dir_all(&directory).unwrap();
    let export = base.join("Design sync.md");
    let entries = entries();
    let mut manifest = test_manifest(
        &id,
        "Design sync",
        MeetingStatus::Complete,
        1_760_000_000_000,
    );
    if initial_with_research {
        manifest.saved_research = saved_research.clone();
    }
    let initial = render_document(&manifest, &entries);
    manifest.saved_research = saved_research;
    manifest.export_path = Some(export.clone());
    manifest.export_sha256 = Some(text_sha256(initial.as_bytes()));
    fs::write(&export, initial).unwrap();
    write_manifest(&directory, &manifest).unwrap();
    (base, directory, export, manifest, entries)
}

fn assert_research(markdown: &str) {
    assert!(markdown.contains("## Research"), "{markdown}");
    assert!(
        markdown.contains("### Which launch plan did we choose?"),
        "{markdown}"
    );
    assert!(
        markdown.contains("The annual plan for the example workspace."),
        "{markdown}"
    );
    assert!(
        markdown.contains("### Who owns the billing handoff?"),
        "{markdown}"
    );
    assert!(
        markdown.contains("[Confluence: Launch plan](https://example.com/launch)"),
        "{markdown}"
    );
    assert!(
        markdown.contains("- Workspace: docs/launch.md"),
        "{markdown}"
    );
    assert!(
        markdown.contains("[GitHub: Issue #42](https://example.com/issues/42)"),
        "{markdown}"
    );
}

#[test]
fn export_renders_saved_research_in_trigger_order_and_omits_it_when_empty() {
    let mut manifest = test_manifest(
        "1760000000000-1",
        "Design sync",
        MeetingStatus::Complete,
        1_760_000_000_000,
    );
    let entries = entries();
    let plain = render_document(&manifest, &entries);
    assert!(!plain.contains("## Research"), "{plain}");
    assert!(plain.contains("\n## Transcript\n\n**You** · 00:01\nHello team.\n\n"));

    manifest.saved_research = sample_research();
    let markdown = render_document(&manifest, &entries);
    assert_research(&markdown);
    let research_at = markdown.find("## Research").unwrap();
    let transcript_at = markdown.find("## Transcript").unwrap();
    assert!(research_at < transcript_at, "{markdown}");
    let first = markdown.find("Which launch plan did we choose?").unwrap();
    let first_answer = markdown
        .find("The annual plan for the example workspace.")
        .unwrap();
    let second = markdown.find("Who owns the billing handoff?").unwrap();
    assert!(first < first_answer && first_answer < second, "{markdown}");
    assert!(
        markdown.contains(&format!("- **Time:** {}", clock(1_760_000_010_000))),
        "{markdown}"
    );
    assert!(
        markdown.contains(&format!("- **Time:** {}", clock(1_760_000_020_000))),
        "{markdown}"
    );

    // A missing question still yields a readable entry, and link labels and
    // targets escape Markdown punctuation.
    manifest.saved_research = vec![saved(
        None,
        "Answer without a question.",
        1_760_000_030_000,
        vec![fixtures::source(
            "Docs",
            "Plan [draft]_v2 *old* `x`",
            Some("https://example.com/a(b)?q=1"),
        )],
    )];
    let markdown = render_document(&manifest, &entries);
    assert!(markdown.contains("### Research"), "{markdown}");
    assert!(
        markdown.contains(
            r"[Docs: Plan \[draft\]\_v2 \*old\* \`x\`](https://example.com/a%28b%29?q=1)"
        ),
        "{markdown}"
    );
}

#[test]
fn finish_export_writes_saved_research_and_old_meetings_render_unchanged() {
    let base = temp("finish");
    let mut manifest = test_manifest(
        "1760000000000-2",
        "Design sync",
        MeetingStatus::Complete,
        1_760_000_000_000,
    );
    manifest.saved_research = sample_research();
    let entries = entries();
    export_final_markdown_to(&base, &mut manifest, &entries);
    let export = manifest.export_path.clone().expect("export path");
    assert!(export.exists());
    assert_eq!(manifest.export_sha256, file_sha256(&export));
    let written = fs::read_to_string(&export).unwrap();
    assert_research(&written);
    assert!(written.contains("**You** · 00:01\nHello team.\n"));
    fs::remove_dir_all(base).unwrap();

    // An older manifest without saved_research and a meeting with no saved
    // research export exactly the plain document, with no Research heading.
    let base = temp("finish-empty");
    let old: MeetingManifest = serde_json::from_value(serde_json::json!({
        "schema_version": 1,
        "id": "1760000000000-3",
        "title": "Design sync",
        "status": "complete",
        "created_at_ms": 1_760_000_000_000_u64,
        "ended_at_ms": 1_760_000_060_000_u64,
        "duration_ms": 60_000,
        "system": {"file": "system.wav", "samples": 0, "dropped_packets": 0},
        "microphone": {"file": "microphone.wav", "samples": 0, "dropped_packets": 0},
        "error": null
    }))
    .unwrap();
    assert!(old.saved_research.is_empty());
    let mut old = old;
    export_final_markdown_to(&base, &mut old, &entries);
    let written = fs::read_to_string(old.export_path.as_ref().unwrap()).unwrap();
    assert!(!written.contains("## Research"), "{written}");
    assert_eq!(written, render_document(&old, &entries));
    fs::remove_dir_all(base).unwrap();
}

#[test]
fn hex_owned_rewrites_keep_research_and_add_it_to_older_exports() {
    // Notes regeneration keeps the section, places Notes above it, and adds
    // it to a Hex-owned export written before saved research existed.
    for initial_with_research in [true, false] {
        let (base, directory, export, manifest, _) =
            owned_meeting("notes", sample_research(), initial_with_research);
        let claim = InProgress::claim(&manifest.id).unwrap();
        let manifest = publish_notes(&directory, claim, notes(), false, false).unwrap();
        let written = fs::read_to_string(&export).unwrap();
        assert_research(&written);
        assert!(written.contains("They agreed to ship on Friday."));
        let summary = written.find("## Summary").unwrap();
        let research = written.find("## Research").unwrap();
        let transcript = written.find("## Transcript").unwrap();
        assert!(summary < research && research < transcript, "{written}");
        assert_eq!(manifest.export_sha256, file_sha256(&export));

        // Regenerating notes keeps a single Research section.
        let claim = InProgress::claim(&manifest.id).unwrap();
        let mut changed = notes();
        changed.summary = "They moved the ship date.".into();
        let manifest = publish_notes(&directory, claim, changed, false, false).unwrap();
        let written = fs::read_to_string(&export).unwrap();
        assert_eq!(written.matches("## Research").count(), 1, "{written}");
        assert!(written.contains("They moved the ship date."));
        assert_research(&written);
        assert_eq!(manifest.export_sha256, file_sha256(&export));
        fs::remove_dir_all(base).unwrap();
    }

    // Tagging keeps the section, adds it to a Hex-owned older export, and
    // keeps ownership hashes current.
    for initial_with_research in [true, false] {
        let (base, directory, export, _, _) =
            owned_meeting("tags", sample_research(), initial_with_research);
        let manifest = tags::set_tags_in(&directory, &["Acme".into()], true).unwrap();
        let written = fs::read_to_string(&export).unwrap();
        assert!(written.starts_with("---\ntags:\n  - \"Acme\"\n---\n\n# Design sync\n"));
        assert_research(&written);
        assert_eq!(manifest.export_sha256, file_sha256(&export));
        fs::remove_dir_all(base).unwrap();
    }

    // Renaming (and the transcript rewrite path) keep the section and add it
    // to a Hex-owned older export.
    for initial_with_research in [true, false] {
        let (base, directory, export, _, entries) =
            owned_meeting("rename", sample_research(), initial_with_research);
        let manifest = rename_meeting_with(&directory, "Arcade planning", false).unwrap();
        let written = fs::read_to_string(&export).unwrap();
        assert!(written.starts_with("# Arcade planning\n"));
        assert_research(&written);
        assert_eq!(manifest.export_sha256, file_sha256(&export));

        let mut manifest = manifest;
        let edited = vec![TranscriptEntry {
            source: MeetingSource::Microphone,
            start_ms: 1_000,
            end_ms: 2_000,
            text: "Edited line.".into(),
            speaker: None,
        }];
        rewrite_export_transcript(&mut manifest, &edited).unwrap();
        let written = fs::read_to_string(&export).unwrap();
        assert!(written.contains("Edited line."));
        assert_research(&written);
        assert_eq!(manifest.export_sha256, file_sha256(&export));
        assert_eq!(entries.len(), 1);
        fs::remove_dir_all(base).unwrap();
    }
}

#[test]
fn user_edited_export_is_never_overwritten_or_given_new_research() {
    let user_edited = "# My own title\n\nMy additions.\n\n## Research\n\n\
        My own research notes.\n\n## Transcript\n\nEdited line.\n";

    // Whole-file transcript rewrites leave a user-edited file byte-for-byte.
    let (base, directory, export, mut manifest, entries) =
        owned_meeting("edited-rewrite", sample_research(), true);
    let original_hash = manifest.export_sha256.clone();
    fs::write(&export, user_edited).unwrap();
    rewrite_export_transcript(&mut manifest, &entries).unwrap();
    assert_eq!(fs::read_to_string(&export).unwrap(), user_edited);
    assert_eq!(manifest.export_sha256, original_hash);

    // Notes regeneration and tagging still merge their known blocks into a
    // user-edited file, but preserve the user's research and never claim it.
    let claim = InProgress::claim(&manifest.id).unwrap();
    let manifest = publish_notes(&directory, claim, notes(), false, false).unwrap();
    let written = fs::read_to_string(&export).unwrap();
    assert!(written.contains("My additions."));
    assert!(written.contains("My own research notes."));
    assert!(!written.contains("The annual plan for the example workspace."));
    assert_eq!(written.matches("## Summary").count(), 1, "{written}");
    // The custom Research heading is the user's, so notes keep the legacy
    // placement before Transcript, after their research.
    let custom_research = written.find("My own research notes.").unwrap();
    let notes_at = written.find(NOTES_START).unwrap();
    let transcript_at = written.find("## Transcript\n\nEdited line.").unwrap();
    assert!(
        custom_research < notes_at && notes_at < transcript_at,
        "{written}"
    );
    assert_eq!(manifest.export_sha256, original_hash);

    fs::write(&export, user_edited).unwrap();
    let manifest = tags::set_tags_in(&directory, &["Acme".into()], true).unwrap();
    let written = fs::read_to_string(&export).unwrap();
    assert!(written.contains("My additions."));
    assert!(written.contains("My own research notes."));
    assert!(!written.contains("The annual plan for the example workspace."));
    assert_eq!(manifest.export_sha256, original_hash);

    // A rename also leaves the custom heading and research untouched.
    fs::write(&export, user_edited).unwrap();
    let manifest = rename_meeting_with(&directory, "Arcade planning", false).unwrap();
    assert_eq!(fs::read_to_string(&export).unwrap(), user_edited);
    assert_eq!(manifest.export_sha256, original_hash);
    fs::remove_dir_all(base).unwrap();
}

#[test]
fn retention_and_delete_leave_exported_research_to_existing_folder_rules() {
    let base = temp("retention");
    let root = base.join("meetings");
    let id = "1760000000000-4";
    let directory = root.join(id);
    fs::create_dir_all(&directory).unwrap();
    let export = base.join("Design sync.md");
    let entries = entries();
    let mut manifest = test_manifest(
        id,
        "Design sync",
        MeetingStatus::Complete,
        1_760_000_000_000,
    );
    manifest.saved_research = sample_research();
    let written = render_document(&manifest, &entries);
    fs::write(&export, &written).unwrap();
    manifest.export_path = Some(export.clone());
    manifest.export_sha256 = Some(text_sha256(written.as_bytes()));
    write_manifest(&directory, &manifest).unwrap();

    // Retention expiry moves only the meeting folder; the exported Markdown
    // keeps its Research section.
    let trashed = base.join("trash");
    retention::trash_expired(&directory, |path| {
        fs::create_dir_all(&trashed)?;
        fs::rename(path, trashed.join(path.file_name().unwrap()))?;
        Ok(())
    })
    .unwrap();
    assert!(!directory.exists());
    assert_eq!(fs::read_to_string(&export).unwrap(), written);
    assert_research(&fs::read_to_string(&export).unwrap());

    // Recreate the meeting and delete it: its exported Markdown goes with it.
    fs::create_dir_all(&directory).unwrap();
    write_manifest(&directory, &manifest).unwrap();
    let trashed_delete = base.join("delete-trash");
    let deleted = delete::delete_in(&root, id, |path| {
        fs::create_dir_all(&trashed_delete)?;
        fs::rename(path, trashed_delete.join(path.file_name().unwrap()))?;
        Ok(())
    })
    .unwrap();
    assert!(deleted.markdown);
    assert!(!export.exists());
    let moved = fs::read_to_string(trashed_delete.join("Design sync.md")).unwrap();
    assert_eq!(moved, written);
    assert_research(&moved);
    fs::remove_dir_all(base).unwrap();
}

#[test]
fn separate_notes_export_keeps_research_in_the_transcript_only() {
    let base = temp("separate");
    let id = format!("markdown-separate-{}", std::process::id());
    let directory = base.join(&id);
    fs::create_dir_all(&directory).unwrap();
    let export = base.join("Design sync.transcript.md");
    let entries = entries();
    let mut manifest = test_manifest(
        &id,
        "Design sync",
        MeetingStatus::Complete,
        1_760_000_000_000,
    );
    manifest.saved_research = sample_research();
    let written = render_document(&manifest, &entries);
    fs::write(&export, &written).unwrap();
    manifest.export_path = Some(export.clone());
    manifest.export_sha256 = Some(text_sha256(written.as_bytes()));
    write_manifest(&directory, &manifest).unwrap();

    let claim = InProgress::claim(&id).unwrap();
    let manifest = publish_notes(&directory, claim, notes(), false, true).unwrap();
    assert_eq!(manifest.export_path.as_deref(), Some(export.as_path()));
    assert_research(&fs::read_to_string(&export).unwrap());
    let notes_path = manifest.notes_export_path.clone().expect("notes file");
    assert_eq!(notes_path, base.join("Design sync.notes.md"));
    let notes_markdown = fs::read_to_string(&notes_path).unwrap();
    assert!(!notes_markdown.contains("## Research"), "{notes_markdown}");
    assert!(
        notes_markdown
            .contains("- **Transcript:** [Design sync.transcript.md](Design%20sync.transcript.md)"),
        "{notes_markdown}"
    );
    assert_eq!(manifest.notes_export_sha256, file_sha256(&notes_path));
    fs::remove_dir_all(base).unwrap();
}

#[test]
fn apply_research_replaces_or_removes_only_the_research_section() {
    let document = "# Title\n\nIntro.\n\n## Transcript\n\nText.\n";
    let research = sample_research();
    let added = apply_research(document, &research);
    assert_research(&added);
    assert!(added.contains("# Title\n\nIntro.\n\n## Research\n"));
    assert!(added.ends_with("\n\n## Transcript\n\nText.\n"));
    assert_eq!(apply_research(&added, &research), added);
    assert_eq!(apply_research(&added, &[]), document);

    // Markdown headings inside an answer never cut the managed section short
    // on a later rewrite, even when the answer quotes a Transcript heading.
    let mut manifest = test_manifest(
        "1760000000000-5",
        "Design sync",
        MeetingStatus::Complete,
        1_760_000_000_000,
    );
    manifest.saved_research = vec![saved(
        Some("What changed?"),
        "We agreed on two steps.\n\n## Details\n\n- First\n- Second\n\n## Transcript\n\nQuoted text.",
        1_760_000_040_000,
        vec![fixtures::source("Workspace", "notes.md", None)],
    )];
    let entries = entries();
    let rendered = render_document(&manifest, &entries);
    assert_eq!(
        apply_research(&rendered, &manifest.saved_research),
        rendered
    );
    let without = apply_research(&rendered, &[]);
    assert!(!without.contains("## Research"), "{without}");
    assert!(!without.contains("## Details"), "{without}");
    assert!(!without.contains("Quoted text."), "{without}");
    assert!(
        without.contains("## Transcript\n\n**You** · 00:01\nHello team.\n"),
        "{without}"
    );
}

#[test]
fn rewrites_preserve_headings_quoted_in_notes_answers_and_turns() {
    let entries = vec![
        TranscriptEntry {
            source: MeetingSource::Microphone,
            start_ms: 1_000,
            end_ms: 2_000,
            text: "Hello team.\n\n## Transcript\n\nQuoted in a turn.\n\n## Research\n\nAlso quoted in a turn.".into(),
            speaker: None,
        },
        TranscriptEntry {
            source: MeetingSource::System,
            start_ms: 5_000,
            end_ms: 6_000,
            text: "Second turn.".into(),
            speaker: None,
        },
    ];
    let mut manifest = test_manifest(
        "1760000000000-6",
        "Design sync",
        MeetingStatus::Complete,
        1_760_000_000_000,
    );
    manifest.saved_research = vec![saved(
        Some("What changed?"),
        "We agreed on two steps.\n\n## Transcript\n\nQuoted in an answer.\n\n## Research\n\nAnother answer heading.\n\n## Details\n\n- First",
        1_760_000_040_000,
        vec![fixtures::source("Workspace", "notes.md", None)],
    )];
    let rendered = render_document(&manifest, &entries);
    assert_eq!(
        apply_research(&rendered, &manifest.saved_research),
        rendered
    );
    let removed = apply_research(&rendered, &[]);
    assert!(!removed.contains("Quoted in an answer."), "{removed}");
    assert!(!removed.contains("Another answer heading."), "{removed}");
    assert!(!removed.contains("## Details"), "{removed}");
    assert!(removed.contains("Quoted in a turn."), "{removed}");
    assert!(removed.contains("Also quoted in a turn."), "{removed}");
    assert!(
        removed.contains("## Transcript\n\n**You** · 00:01\nHello team."),
        "{removed}"
    );
    assert!(
        removed.contains("**Them** · 00:05\nSecond turn."),
        "{removed}"
    );

    // A notes rewrite keeps the quoted headings in the summary, answer, and
    // turn bodies without treating any of them as section boundaries.
    let base = temp("quoted");
    let id = format!("markdown-quoted-{}", std::process::id());
    let directory = base.join(&id);
    fs::create_dir_all(&directory).unwrap();
    let export = base.join("Design sync.md");
    let mut initial = manifest.clone();
    initial.export_path = Some(export.clone());
    let rendered = render_document(&initial, &entries);
    initial.export_sha256 = Some(text_sha256(rendered.as_bytes()));
    fs::write(&export, &rendered).unwrap();
    write_manifest(&directory, &initial).unwrap();

    let mut changed = notes();
    changed.summary = "They agreed to ship on Friday.\n\n## Transcript\n\nNot the transcript.\n\n## Research\n\nNot the managed research.".into();
    let claim = InProgress::claim(&id).unwrap();
    let manifest = publish_notes(&directory, claim, changed, false, false).unwrap();
    let written = fs::read_to_string(&export).unwrap();
    assert_eq!(written.matches(NOTES_START).count(), 1, "{written}");
    let notes_end = written.find(NOTES_END).unwrap();
    let not_transcript = written.find("Not the transcript.").unwrap();
    let managed_entry = written.find("### What changed?").unwrap();
    let transcript_heading = written
        .find("## Transcript\n\n**You** · 00:01\nHello team.")
        .unwrap();
    assert!(not_transcript < notes_end, "{written}");
    assert!(notes_end < managed_entry, "{written}");
    assert!(managed_entry < transcript_heading, "{written}");
    assert!(written.contains("Quoted in an answer."), "{written}");
    assert!(written.contains("Quoted in a turn."), "{written}");
    assert!(written.contains("Also quoted in a turn."), "{written}");
    assert!(
        written.contains("**Them** · 00:05\nSecond turn."),
        "{written}"
    );
    assert_eq!(manifest.export_sha256, file_sha256(&export));

    // Regenerating notes again leaves every quoted heading and turn intact.
    let claim = InProgress::claim(&id).unwrap();
    let mut again = notes();
    again.summary = "They moved the ship date.".into();
    let manifest = publish_notes(&directory, claim, again, false, false).unwrap();
    let written = fs::read_to_string(&export).unwrap();
    assert_eq!(written.matches(NOTES_START).count(), 1, "{written}");
    assert!(written.contains("Quoted in an answer."), "{written}");
    assert!(written.contains("Quoted in a turn."), "{written}");
    assert!(written.contains("Also quoted in a turn."), "{written}");
    assert!(
        written.contains("**Them** · 00:05\nSecond turn."),
        "{written}"
    );
    assert_eq!(manifest.export_sha256, file_sha256(&export));
    fs::remove_dir_all(base).unwrap();
}
