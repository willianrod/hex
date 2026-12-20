//! Deterministic spoken research-trigger matcher over microphone transcript
//! entries. It tracks the last microphone entry's processed text so rolling
//! extensions and revisions only consider newly complete occurrences of the
//! phrase, never retriggering one already consumed.

use std::time::Instant;

use super::context::triggers_in_text;
use super::{TRIGGER_COOLDOWN, Trigger};
use crate::dictation::voice_prompt::words;
use crate::meeting::{MeetingSource, TranscriptEntry};

struct ProcessedTail {
    start_ms: u64,
    text: String,
}

/// Tracks microphone transcript entries and emits the newest newly completed
/// trigger in each observed batch.
pub struct Detector {
    initialized: bool,
    phrase: Option<String>,
    tail: Option<ProcessedTail>,
    last_fired: Option<(String, Instant)>,
}

impl Default for Detector {
    fn default() -> Self {
        Self::new()
    }
}

impl Detector {
    pub fn new() -> Self {
        Self {
            initialized: false,
            phrase: None,
            tail: None,
            last_fired: None,
        }
    }

    pub fn reset(&mut self) {
        *self = Self::new();
    }

    /// Records the current transcript edge without matching it, so attaching
    /// mid-meeting or turning the lab on never replays old speech.
    pub fn prime(&mut self, entries: &[TranscriptEntry]) {
        self.reset();
        self.tail = capture_tail(entries);
        self.initialized = true;
    }

    /// Observes `entries` at `now`; returns the newest trigger for newly
    /// completed microphone speech in this batch, respecting the cooldown.
    pub fn observe(
        &mut self,
        entries: &[TranscriptEntry],
        phrase: &str,
        now: Instant,
    ) -> Option<Trigger> {
        let accepted = match &self.phrase {
            Some(previous) if previous == phrase => None,
            Some(_) => {
                let accepted = crate::dictation::voice_prompt::accepted_phrase_or(
                    phrase,
                    super::DEFAULT_PHRASE,
                );
                (self.phrase.as_deref() != Some(accepted.as_str())).then_some(accepted)
            }
            None => Some(crate::dictation::voice_prompt::accepted_phrase_or(
                phrase,
                super::DEFAULT_PHRASE,
            )),
        };
        if !self.initialized {
            self.tail = capture_tail(entries);
            self.last_fired = None;
            self.initialized = true;
            self.phrase = accepted;
            return None;
        }
        if let Some(accepted) = accepted {
            if self.phrase.is_some() {
                // A changed phrase starts from the current transcript edge, so
                // speech from before the edit is never matched with the new
                // words.
                self.phrase = Some(accepted);
                self.tail = capture_tail(entries);
                self.last_fired = None;
                return None;
            }
            self.phrase = Some(accepted);
        }
        let phrase = self
            .phrase
            .as_deref()
            .expect("observation keeps a validated phrase");
        let microphone: Vec<&TranscriptEntry> = entries
            .iter()
            .filter(|entry| entry.source == MeetingSource::Microphone)
            .collect();
        let mut candidates: Vec<(&TranscriptEntry, usize)> = Vec::new();
        if let Some(tail) = &self.tail {
            if let Some(index) = microphone
                .iter()
                .position(|entry| entry.start_ms == tail.start_ms)
            {
                let consumed = triggers_in_text(&tail.text, phrase).len();
                candidates.push((microphone[index], consumed));
                candidates.extend(microphone[index + 1..].iter().map(|entry| (*entry, 0)));
            } else {
                let start = microphone
                    .iter()
                    .position(|entry| entry.start_ms >= tail.start_ms)
                    .unwrap_or(microphone.len());
                candidates.extend(microphone[start..].iter().map(|entry| (*entry, 0)));
            }
        } else {
            candidates.extend(microphone.iter().map(|entry| (*entry, 0)));
        }
        let mut fired = None;
        let mut fired_key = None;
        let previous = self.last_fired.clone();
        for (entry, consumed) in candidates {
            for trigger in triggers_in_text(&entry.text, phrase)
                .into_iter()
                .skip(consumed)
            {
                let key = cooldown_key(phrase);
                if previous.as_ref().is_some_and(|(last_key, last)| {
                    *last_key == key && now.saturating_duration_since(*last) < TRIGGER_COOLDOWN
                }) {
                    continue;
                }
                fired_key = Some(key);
                // A later trigger in the same poll batch supersedes an
                // earlier one instead of being dropped with the consumed tail.
                fired = Some(trigger);
            }
        }
        if let Some(key) = fired_key {
            self.last_fired = Some((key, now));
        }
        self.tail = capture_tail(entries);
        fired
    }
}

fn capture_tail(entries: &[TranscriptEntry]) -> Option<ProcessedTail> {
    entries
        .iter()
        .rev()
        .find(|entry| entry.source == MeetingSource::Microphone)
        .map(|entry| ProcessedTail {
            start_ms: entry.start_ms,
            text: entry.text.clone(),
        })
}

/// Cooldown identity is the normalized matched phrase alone, so repeated
/// recognition of the same utterance with revised trailing words stays held.
fn cooldown_key(phrase: &str) -> String {
    words(phrase)
        .into_iter()
        .map(|word| word.key)
        .collect::<Vec<_>>()
        .join(" ")
}
