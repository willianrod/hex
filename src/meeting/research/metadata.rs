//! Meeting metadata for research requests, read from the meeting manifest
//! while a recording is still being written.

use crate::meeting::{MeetingManifest, Speakers};

/// Metadata sent with a research request; absent calendar or app details are
/// simply omitted from the prompt.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct MeetingMetadata {
    pub title: String,
    pub app: Option<String>,
    pub calendar_title: Option<String>,
    pub attendees: Vec<String>,
    pub transcript_language: Option<String>,
    pub speakers: Speakers,
}

impl MeetingMetadata {
    pub(super) fn from_manifest(manifest: &MeetingManifest) -> Self {
        let calendar = manifest.calendar.as_ref();
        Self {
            title: crate::meeting::display_title(manifest),
            app: manifest.app.clone(),
            calendar_title: calendar.map(|calendar| calendar.title.clone()),
            attendees: calendar
                .map(|calendar| calendar.attendees.clone())
                .unwrap_or_default(),
            transcript_language: manifest.transcript_language.clone(),
            speakers: manifest.speakers.clone(),
        }
    }
}

/// Loads the meeting's metadata from its manifest, falling back to the title
/// the recording capsule knows while the manifest is being written.
pub fn load_metadata(meeting_id: &str, fallback_title: &str) -> MeetingMetadata {
    manifest_metadata(meeting_id).unwrap_or_else(|| MeetingMetadata {
        title: fallback_title.to_owned(),
        ..Default::default()
    })
}

fn manifest_metadata(meeting_id: &str) -> Option<MeetingMetadata> {
    if meeting_id.is_empty() || meeting_id.contains('/') || meeting_id.contains('\\') {
        return None;
    }
    let root = crate::meeting::root().ok()?;
    let bytes = std::fs::read(root.join(meeting_id).join("manifest.json")).ok()?;
    let manifest: MeetingManifest = serde_json::from_slice(&bytes).ok()?;
    Some(MeetingMetadata::from_manifest(&manifest))
}

/// The OpenCode session title for a meeting's research session.
pub(super) fn research_title(meeting_title: &str) -> String {
    let title = meeting_title.trim();
    if title.is_empty() {
        "Hex research".to_owned()
    } else {
        format!("Hex research · {title}")
    }
}
