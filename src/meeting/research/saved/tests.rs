//! Saved research manifest, ordering, locking, and folder-move tests.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use super::super::card::ResearchSource;
use super::*;
use crate::meeting::notes::InProgress;
use crate::meeting::research::LabGuard;
use crate::meeting::{MeetingManifest, MeetingStatus, read_manifest, write_manifest};

fn temp_root(name: &str) -> PathBuf {
    let root =
        std::env::temp_dir().join(format!("hex-research-save-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    root
}

fn manifest_json(id: &str, status: MeetingStatus) -> serde_json::Value {
    serde_json::json!({
        "schema_version": 1,
        "id": id,
        "title": "Design sync",
        "status": status,
        "created_at_ms": 1_760_000_000_000_u64,
        "ended_at_ms": null,
        "duration_ms": null,
        "system": {"file": "system.wav", "samples": 0, "dropped_packets": 0},
        "microphone": {"file": "microphone.wav", "samples": 0, "dropped_packets": 0},
        "error": null
    })
}

fn write_meeting(root: &Path, id: &str, status: MeetingStatus) -> PathBuf {
    let directory = root.join(id);
    fs::create_dir_all(&directory).unwrap();
    let manifest: MeetingManifest = serde_json::from_value(manifest_json(id, status)).unwrap();
    write_manifest(&directory, &manifest).unwrap();
    directory
}

fn source(service: &str, title: &str, link: Option<&str>) -> ResearchSource {
    ResearchSource {
        service: service.into(),
        title: title.into(),
        link: link.map(str::to_owned),
    }
}

fn entry(question: Option<&str>, answer: &str, created_at_ms: u64) -> SavedResearch {
    SavedResearch {
        question: question.map(str::to_owned),
        answer: answer.into(),
        sources: vec![source(
            "Confluence",
            "Launch plan",
            Some("https://example.com/launch"),
        )],
        created_at_ms,
        model: Some("anthropic/claude-sonnet-4-5".into()),
        session_id: "ses_research".into(),
    }
}

#[test]
fn old_manifests_read_empty_and_empty_saved_research_is_omitted() {
    let old: MeetingManifest =
        serde_json::from_value(manifest_json("old", MeetingStatus::Complete)).unwrap();
    assert!(old.saved_research.is_empty());
    let serialized = serde_json::to_value(&old).unwrap();
    assert!(
        serialized.get("saved_research").is_none(),
        "an empty saved research list is omitted when serializing"
    );

    let mut with_entry = old;
    with_entry.saved_research.push(entry(
        Some("Which plan?"),
        "The annual plan.",
        1_760_000_010_000,
    ));
    let round_trip: MeetingManifest =
        serde_json::from_value(serde_json::to_value(&with_entry).unwrap()).unwrap();
    assert_eq!(round_trip.saved_research, with_entry.saved_research);
    assert_eq!(
        round_trip.saved_research[0].sources[0].link.as_deref(),
        Some("https://example.com/launch")
    );
}

#[test]
fn saving_appends_entries_in_trigger_order_and_keeps_all_fields() {
    let _lab = LabGuard::enable();
    let root = temp_root("order");
    let id = "order-meeting";
    write_meeting(&root, id, MeetingStatus::Complete);

    let first = entry(Some("Which plan?"), "The annual plan.", 1_760_000_010_000);
    let second = entry(
        None,
        "The billing team owns the handoff.",
        1_760_000_020_000,
    );
    save_research_in(&root, id, first.clone()).unwrap();
    save_research_in(&root, id, second.clone()).unwrap();

    let stored = read_manifest(&root.join(id)).unwrap();
    assert_eq!(stored.saved_research, vec![first, second]);
    let serialized = serde_json::to_value(&stored).unwrap();
    let saved = serialized["saved_research"].as_array().unwrap();
    assert_eq!(saved.len(), 2);
    assert_eq!(saved[0]["question"], "Which plan?");
    assert_eq!(saved[1]["answer"], "The billing team owns the handoff.");
    assert_eq!(saved[0]["model"], "anthropic/claude-sonnet-4-5");
    assert_eq!(saved[0]["session_id"], "ses_research");
    assert_eq!(saved[0]["created_at_ms"], 1_760_000_010_000_u64);
    let _ = fs::remove_dir_all(root);
}

#[test]
fn a_delayed_earlier_save_is_inserted_in_trigger_order() {
    let _lab = LabGuard::enable();
    let root = temp_root("delayed-order");
    let id = "delayed-order-meeting";
    write_meeting(&root, id, MeetingStatus::Recording);

    let first = entry(Some("First?"), "First answer.", 1_760_000_010_000);
    let second = entry(Some("Second?"), "Second answer.", 1_760_000_020_000);
    let third = entry(Some("Third?"), "Third answer.", 1_760_000_030_000);
    // The third save lands first while the first two are still delayed.
    save_research_in(&root, id, third.clone()).unwrap();
    save_research_in(&root, id, first.clone()).unwrap();
    save_research_in(&root, id, second.clone()).unwrap();

    let stored = read_manifest(&root.join(id)).unwrap();
    assert_eq!(stored.saved_research, vec![first, second, third]);
    let _ = fs::remove_dir_all(root);
}

#[test]
fn saving_is_lab_gated_and_refuses_missing_or_claimed_meetings() {
    let root = temp_root("refusals");
    let id = "refused-meeting";
    write_meeting(&root, id, MeetingStatus::Complete);
    let before = fs::read(root.join(id).join("manifest.json")).unwrap();

    assert_eq!(
        save_research_in(&root, id, entry(Some("Q?"), "Answer.", 1)),
        Err(SaveError::Disabled)
    );
    assert_eq!(
        fs::read(root.join(id).join("manifest.json")).unwrap(),
        before,
        "nothing changed while the lab was off"
    );

    let _lab = LabGuard::enable();
    assert_eq!(
        save_research_in(&root, "missing", entry(Some("Q?"), "Answer.", 1)),
        Err(SaveError::Unavailable)
    );
    assert_eq!(
        save_research_in(&root, "../escape", entry(Some("Q?"), "Answer.", 1)),
        Err(SaveError::Unavailable)
    );

    let claim = InProgress::claim(id).unwrap();
    assert_eq!(
        save_research_in(&root, id, entry(Some("Q?"), "Answer.", 1)),
        Err(SaveError::Claimed)
    );
    assert_eq!(
        fs::read(root.join(id).join("manifest.json")).unwrap(),
        before
    );
    drop(claim);
    save_research_in(&root, id, entry(Some("Q?"), "Answer.", 1)).unwrap();

    let _ = fs::remove_dir_all(root);
}

#[test]
fn a_failed_manifest_write_leaves_the_record_unchanged() {
    let _lab = LabGuard::enable();
    let root = temp_root("write-failure");
    let id = "broken-meeting";
    let directory = root.join(id);
    fs::create_dir_all(&directory).unwrap();
    let bytes = b"not json".to_vec();
    fs::write(directory.join("manifest.json"), &bytes).unwrap();
    assert_eq!(
        save_research_in(&root, id, entry(Some("Q?"), "Answer.", 1)),
        Err(SaveError::Failed)
    );
    assert_eq!(fs::read(directory.join("manifest.json")).unwrap(), bytes);
    let _ = fs::remove_dir_all(root);
}

#[test]
fn a_live_save_does_not_clobber_recorder_updates_or_a_rename() {
    let _lab = LabGuard::enable();
    let root = temp_root("recorder");
    let id = "recording-meeting";
    let directory = write_meeting(&root, id, MeetingStatus::Recording);
    let mut recorder = read_manifest(&directory).unwrap();

    save_research_in(&root, id, entry(Some("First?"), "First answer.", 1)).unwrap();
    recorder.provisional_title = Some("Recorder title".into());
    crate::meeting::write_recording_manifest(&directory, &mut recorder).unwrap();
    assert_eq!(recorder.saved_research.len(), 1);
    let stored = read_manifest(&directory).unwrap();
    assert_eq!(stored.provisional_title.as_deref(), Some("Recorder title"));
    assert_eq!(stored.saved_research.len(), 1);

    save_research_in(&root, id, entry(Some("Second?"), "Second answer.", 2)).unwrap();
    crate::meeting::write::rename(&directory, "Renamed call", false).unwrap();
    recorder.chapters.push(crate::meeting::Chapter {
        title: "Wrap-up".into(),
        summary: "Closing items.".into(),
        start_ms: 5_000,
    });
    crate::meeting::write_recording_manifest(&directory, &mut recorder).unwrap();

    let stored = read_manifest(&directory).unwrap();
    assert_eq!(stored.title, "Renamed call");
    assert_eq!(stored.chapters.len(), 1);
    assert_eq!(
        stored
            .saved_research
            .iter()
            .filter_map(|item| item.question.as_deref())
            .collect::<Vec<_>>(),
        ["First?", "Second?"],
        "neither the recorder nor the rename dropped saved entries"
    );
    let _ = fs::remove_dir_all(root);
}

#[test]
fn concurrent_recorder_writes_and_live_saves_keep_every_update() {
    let _lab = LabGuard::enable();
    let root = temp_root("concurrent");
    let id = "concurrent-meeting";
    let directory = write_meeting(&root, id, MeetingStatus::Recording);
    let mut initial = read_manifest(&directory).unwrap();
    initial.provisional_title = Some("Start".into());
    crate::meeting::write_recording_manifest(&directory, &mut initial).unwrap();

    let recorder_dir = directory.clone();
    let recorder = std::thread::spawn(move || {
        let mut manifest = read_manifest(&recorder_dir).unwrap();
        for index in 0..40 {
            manifest.provisional_title = Some(format!("Recorder {index}"));
            crate::meeting::write_recording_manifest(&recorder_dir, &mut manifest)
                .expect("recorder write");
            std::thread::sleep(Duration::from_millis(1));
        }
    });
    for index in 0..8 {
        let answer = format!("Saved answer {index}.");
        save_research_in(&root, id, entry(None, &answer, index as u64)).unwrap();
    }
    recorder.join().unwrap();

    let stored = read_manifest(&directory).unwrap();
    assert_eq!(stored.provisional_title.as_deref(), Some("Recorder 39"));
    assert_eq!(
        stored
            .saved_research
            .iter()
            .map(|item| item.answer.as_str())
            .collect::<Vec<_>>(),
        (0..8)
            .map(|index| format!("Saved answer {index}."))
            .collect::<Vec<_>>()
    );
    let _ = fs::remove_dir_all(root);
}

#[test]
fn saved_research_follows_delete_trash_and_retention_folder_moves() {
    let _lab = LabGuard::enable();
    let root = temp_root("moves");
    let id = "moved-meeting";
    let directory = write_meeting(&root, id, MeetingStatus::Complete);
    save_research_in(&root, id, entry(Some("Kept?"), "Yes.", 1)).unwrap();

    let trash = root.join("trash");
    let moved = crate::meeting::delete::delete_in(&root, id, |path| {
        fs::create_dir_all(&trash)?;
        fs::rename(path, trash.join(path.file_name().unwrap()))?;
        Ok(())
    })
    .expect("deleted meeting moves with its record");
    assert_eq!(moved.id, id);
    assert!(!directory.exists());
    let after_delete = read_manifest(&trash.join(id)).unwrap();
    assert_eq!(after_delete.saved_research.len(), 1);
    assert_eq!(
        after_delete.saved_research[0].question.as_deref(),
        Some("Kept?")
    );

    let expired_root = root.join("expired");
    fs::create_dir_all(&expired_root).unwrap();
    let expired_dir = write_meeting(&expired_root, id, MeetingStatus::Complete);
    save_research_in(&expired_root, id, entry(Some("Expired?"), "Yes.", 2)).unwrap();
    crate::meeting::retention::trash_expired(&expired_dir, |path| {
        fs::create_dir_all(&trash)?;
        fs::rename(
            path,
            trash.join(format!(
                "expired-{}",
                path.file_name().unwrap().to_string_lossy()
            )),
        )?;
        Ok(())
    })
    .expect("expiry moves the folder");
    let after_expiry = read_manifest(&trash.join(format!("expired-{id}"))).unwrap();
    assert_eq!(after_expiry.saved_research.len(), 1);
    assert_eq!(
        after_expiry.saved_research[0].question.as_deref(),
        Some("Expired?")
    );
    let _ = fs::remove_dir_all(root);
}
