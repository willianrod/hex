//! Saved research: the additive meeting-record list written only when the
//! user explicitly saves a completed research answer.

use std::path::Path;

use serde::{Deserialize, Serialize};

use super::card::ResearchSource;
use super::lifecycle::lab_enabled;
use super::{Controller, SaveState};
use crate::meeting::delete::plausible_id;
use crate::meeting::notes::InProgress;
use crate::meeting::write::MeetingWrite;

/// One completed research answer the user saved into the meeting record.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct SavedResearch {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub question: Option<String>,
    pub answer: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sources: Vec<ResearchSource>,
    pub created_at_ms: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    pub session_id: String,
}

/// Why a completed answer was not saved. The card shows one clear message;
/// the variants keep the controller's refusal precise.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SaveError {
    /// Labs › Meeting research is off.
    Disabled,
    /// The card has no completed answer to save.
    Incomplete,
    /// The card is already saving or saved.
    Busy,
    /// Another writer holds this meeting.
    Claimed,
    /// The meeting's record no longer exists.
    Unavailable,
    /// Writing the meeting record failed.
    Failed,
}

impl Controller {
    /// Saves the current completed card into the meeting record. Only a
    /// completed, not-yet-saved card while the lab is on can start a save;
    /// the card transitions through Saving to Saved or Failed. Returns the
    /// persistence error so callers and tests see why a save failed.
    pub fn save(&self) -> Result<(), SaveError> {
        if !lab_enabled() {
            return Err(SaveError::Disabled);
        }
        let (meeting_id, generation, entry, saving_card) = {
            let mut state = self.inner.lock();
            if !lab_enabled() {
                return Err(SaveError::Disabled);
            }
            let meeting_id = state.meeting_id.clone().ok_or(SaveError::Unavailable)?;
            let card = state.card.as_ref().ok_or(SaveError::Incomplete)?;
            if card.save == SaveState::Saved {
                return Ok(());
            }
            if !card.can_save() {
                return Err(if card.save == SaveState::Saving {
                    SaveError::Busy
                } else {
                    SaveError::Incomplete
                });
            }
            let session = state.session.clone().ok_or(SaveError::Unavailable)?;
            let entry = card
                .saved_research(&session, crate::desktop::events::now_ms())
                .ok_or(SaveError::Incomplete)?;
            let generation = state.generation;
            let card = state.card.as_mut().ok_or(SaveError::Incomplete)?;
            card.save = SaveState::Saving;
            (meeting_id, generation, entry, card.clone())
        };
        self.inner.notify(generation, Some(saving_card));
        let result = (self.inner.saver)(&meeting_id, entry);
        let updated = {
            let mut state = self.inner.lock();
            if state.generation != generation
                || state.meeting_id.as_deref() != Some(meeting_id.as_str())
            {
                None
            } else {
                state.card.as_mut().and_then(|card| {
                    if card.is_complete() && card.save == SaveState::Saving {
                        card.save = if result.is_ok() {
                            SaveState::Saved
                        } else {
                            SaveState::Failed
                        };
                        Some(card.clone())
                    } else {
                        None
                    }
                })
            }
        };
        if let Some(card) = updated {
            self.inner.notify(generation, Some(card));
        }
        result
    }

    #[cfg(test)]
    pub(crate) fn seed_card(&self, meeting_id: &str, card: super::Card) {
        let mut state = self.inner.lock();
        state.meeting_id = Some(meeting_id.to_owned());
        state.session = super::SessionId::parse("ses_research_test").ok();
        state.generation = 0;
        state.card = Some(card);
    }
}

/// Saves one completed answer into meeting `id`'s manifest under the usual
/// writer claim and manifest lock. The lab gate is checked at the point the
/// write starts, so nothing is stored while the lab is off.
pub fn save_research(id: &str, entry: SavedResearch) -> Result<(), SaveError> {
    if !lab_enabled() {
        return Err(SaveError::Disabled);
    }
    let root = crate::meeting::root().map_err(|_| SaveError::Unavailable)?;
    save_research_in(&root, id, entry)
}

/// [`save_research`] against an explicit meetings root, for tests.
pub(crate) fn save_research_in(
    root: &Path,
    id: &str,
    entry: SavedResearch,
) -> Result<(), SaveError> {
    if !lab_enabled() {
        return Err(SaveError::Disabled);
    }
    if entry.answer.trim().is_empty() {
        return Err(SaveError::Incomplete);
    }
    if !plausible_id(id) {
        return Err(SaveError::Unavailable);
    }
    let directory = root.join(id);
    if !directory.join("manifest.json").is_file() {
        return Err(SaveError::Unavailable);
    }
    let claim = InProgress::claim(id).ok_or(SaveError::Claimed)?;
    MeetingWrite::claimed(&directory, claim)
        .update(|manifest| {
            manifest.saved_research.push(entry);
            Ok(())
        })
        .map(|_| ())
        .map_err(|_| SaveError::Failed)
}

#[cfg(test)]
#[path = "saved/tests.rs"]
mod tests;
