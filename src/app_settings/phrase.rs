//! Shared validation for saved spoken trigger phrases.

use serde::Deserialize;

/// A saved spoken phrase (voice prompt, stop phrase, clipboard phrase, or
/// meeting research trigger) must pass
/// [`crate::dictation::voice_prompt::phrase_problem`]; another value fails to
/// load, so the field returns to its default with the usual launch note.
pub(super) fn deserialize_phrase<'de, D>(deserializer: D) -> Result<String, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let phrase = String::deserialize(deserializer)?;
    let phrase = phrase.trim();
    match crate::dictation::voice_prompt::phrase_problem(phrase) {
        Some(problem) => Err(serde::de::Error::custom(problem.message())),
        None => Ok(phrase.to_owned()),
    }
}
