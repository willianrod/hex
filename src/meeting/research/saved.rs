//! Saved research: the additive meeting-record list written only when the
//! user explicitly saves a completed research answer.

use std::path::Path;

use serde::{Deserialize, Serialize};

use super::card::ResearchSource;
use super::lifecycle::lab_enabled;
use super::{Card, Controller, SaveState, SessionId};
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
    /// Milliseconds since the Unix epoch when the research card was
    /// triggered; entries stay ordered by this timestamp (trigger order).
    pub created_at_ms: u64,
    /// The answering OpenCode `provider/model` reference as its stable wire
    /// string (`ModelRef` display form). Kept as a string deliberately so the
    /// additive manifest entry survives typed reference changes and stays
    /// readable by older/newer manifests.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// The answering OpenCode session id (`ses_…`) as its stable wire
    /// string, for the same manifest-compatibility boundary as `model`.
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

struct SavePending {
    meeting_id: String,
    entry: SavedResearch,
    card: Card,
}

enum SaveStart {
    AlreadySaved,
    Saving(Box<SavePending>),
}

fn refuse_save(
    card: &mut Option<Card>,
    error: SaveError,
) -> Result<SaveStart, (SaveError, Option<Box<Card>>)> {
    let failed = card.as_mut().and_then(|card| {
        if card.fail_save() {
            Some(Box::new(card.clone()))
        } else {
            None
        }
    });
    Err((error, failed))
}

/// Decides and begins one save on the locked controller state. An early
/// refusal returns the error and any failed-card update to announce after
/// releasing the lock.
fn begin_save(
    meeting_id: Option<&String>,
    session: Option<&SessionId>,
    card: &mut Option<Card>,
    created_at_ms: u64,
) -> Result<SaveStart, (SaveError, Option<Box<Card>>)> {
    let Some(meeting_id) = meeting_id else {
        return refuse_save(card, SaveError::Unavailable);
    };
    let Some(current) = card.as_ref() else {
        return Err((SaveError::Incomplete, None));
    };
    if current.save == SaveState::Saved {
        return Ok(SaveStart::AlreadySaved);
    }
    if !current.can_save() {
        return Err((
            if current.save == SaveState::Saving {
                SaveError::Busy
            } else {
                SaveError::Incomplete
            },
            None,
        ));
    }
    let Some(session) = session else {
        return refuse_save(card, SaveError::Unavailable);
    };
    let Some(entry) = current.saved_research(session, created_at_ms) else {
        return refuse_save(card, SaveError::Incomplete);
    };
    let Some(current) = card.as_mut() else {
        return Err((SaveError::Incomplete, None));
    };
    if !current.begin_save() {
        return Err((SaveError::Incomplete, None));
    }
    Ok(SaveStart::Saving(Box::new(SavePending {
        meeting_id: meeting_id.clone(),
        entry,
        card: current.clone(),
    })))
}

impl Controller {
    /// Saves the current completed card into the meeting record. Only a
    /// completed, not-yet-saved card while the lab is on can start a save;
    /// the card transitions Ready to Saving to Saved/Failed. A refusal before
    /// Saving also marks a complete card Failed so the card shows its
    /// retryable error; Disabled stays inert while the lab is off. Returns
    /// the persistence error so callers and tests see why a save failed.
    pub fn save(&self) -> Result<(), SaveError> {
        if !lab_enabled() {
            return Err(SaveError::Disabled);
        }
        let (generation, outcome) = {
            let mut state = self.inner.lock();
            if !lab_enabled() {
                return Err(SaveError::Disabled);
            }
            let generation = state.generation;
            let state = &mut *state;
            let outcome = begin_save(
                state.meeting_id.as_ref(),
                state.session.as_ref(),
                &mut state.card,
                state.card_created_at_ms,
            );
            (generation, outcome)
        };
        let (meeting_id, entry, saving_card) = match outcome {
            Ok(SaveStart::AlreadySaved) => return Ok(()),
            Ok(SaveStart::Saving(pending)) => {
                let SavePending {
                    meeting_id,
                    entry,
                    card,
                } = *pending;
                (meeting_id, entry, card)
            }
            Err((error, failed)) => {
                if let Some(card) = failed {
                    self.inner.notify(generation, Some(*card));
                }
                return Err(error);
            }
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
                    if card.finish_save(result.is_ok()) {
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

    /// Surfaces a save whose worker never started as the card's retryable
    /// Failed state, announcing the change like any other save transition.
    pub fn fail_save(&self) -> bool {
        let (generation, failed) = {
            let mut state = self.inner.lock();
            let generation = state.generation;
            let failed = state.card.as_mut().and_then(|card| {
                if card.fail_save() {
                    Some(card.clone())
                } else {
                    None
                }
            });
            (generation, failed)
        };
        if let Some(card) = failed {
            self.inner.notify(generation, Some(card));
            true
        } else {
            false
        }
    }

    #[cfg(test)]
    pub(crate) fn seed_card(&self, meeting_id: &str, card: super::Card) {
        let mut state = self.inner.lock();
        state.meeting_id = Some(meeting_id.to_owned());
        state.session = super::SessionId::parse("ses_research_test").ok();
        state.generation = 0;
        state.card_created_at_ms = crate::desktop::events::now_ms();
        state.last_card_created_at_ms = state.card_created_at_ms;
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
            // Saves can finish out of trigger order when one write is slow;
            // keep the list in the trigger timestamp captured on each card.
            manifest
                .saved_research
                .sort_by_key(|entry| entry.created_at_ms);
            Ok(())
        })
        .map(|_| ())
        .map_err(|_| SaveError::Failed)
}

#[cfg(test)]
#[path = "saved/tests.rs"]
mod tests;
