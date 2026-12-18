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

/// Tracks microphone transcript entries and emits one trigger per newly
/// completed occurrence of the configured phrase.
pub struct Detector {
    meeting_id: Option<String>,
    initialized: bool,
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
            meeting_id: None,
            initialized: false,
            tail: None,
            last_fired: None,
        }
    }

    pub fn reset(&mut self) {
        *self = Self::new();
    }

    /// Records the current transcript edge without matching it, so attaching
    /// mid-meeting or turning the lab on never replays old speech.
    pub fn prime(&mut self, meeting_id: &str, entries: &[TranscriptEntry]) {
        self.reset();
        self.meeting_id = Some(meeting_id.to_owned());
        self.tail = capture_tail(entries);
        self.initialized = true;
    }

    /// Observes `entries` at `now`; returns one trigger for newly completed
    /// microphone speech, respecting the cooldown.
    pub fn observe(
        &mut self,
        meeting_id: &str,
        entries: &[TranscriptEntry],
        phrase: &str,
        now: Instant,
    ) -> Option<Trigger> {
        if self.meeting_id.as_deref() != Some(meeting_id) || !self.initialized {
            self.prime(meeting_id, entries);
            return None;
        }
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
        'entries: for (entry, consumed) in candidates {
            for trigger in triggers_in_text(&entry.text, phrase)
                .into_iter()
                .skip(consumed)
            {
                let key = cooldown_key(phrase, &trigger);
                if self.last_fired.as_ref().is_some_and(|(last_key, last)| {
                    *last_key == key && now.saturating_duration_since(*last) < TRIGGER_COOLDOWN
                }) {
                    continue;
                }
                self.last_fired = Some((key, now));
                fired = Some(trigger);
                break 'entries;
            }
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

/// Cooldown identity is the normalized matched phrase and its explicit
/// question, so nearby wording around the same utterance cannot bypass it.
fn cooldown_key(phrase: &str, trigger: &Trigger) -> String {
    let mut parts: Vec<String> = words(phrase).into_iter().map(|word| word.key).collect();
    if let Some(question) = trigger.question.as_deref() {
        parts.extend(words(question).into_iter().map(|word| word.key));
    }
    parts.join(" ")
}
