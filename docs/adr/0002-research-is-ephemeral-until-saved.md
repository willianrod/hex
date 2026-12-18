# Research is ephemeral until explicitly saved

A **research card** streams its answer during the meeting and is discarded when dismissed, superseded by another trigger, or when the meeting ends — unless the user presses Save. Saving stores the question, answer, **research sources**, timestamp, and answering model/session in the meeting's own record, where it follows the meeting's retention and Trash, appears in a Research section in Meetings detail, and is included in the exported Markdown under `## Research` (so `hex meetings show` and agents reading the Markdown see it). Unsaved research is never written into the transcript, notes, History, or exports.

## Considered Options

- **Auto-saving every research exchange**: rejected because unvetted agent output would widen the meeting record and its retention without the user asking, and noisy lookups would clutter the meeting and its exports.
- **Never persisting research**: rejected because useful answers, decisions, and sources would vanish with the overlay and could not be reviewed or handed to agents later; an explicit Save keeps the useful ones with the meeting.
- **Standalone research file outside the meeting record**: rejected because saved answers belong with the meeting for retention, deletion, and Markdown export to follow automatically.

## Consequences

- The Save button is unavailable until the answer finishes; once saved it reads as saved, the card remains readable, and a meeting can hold multiple saved entries in trigger order.
- Saving works while the meeting is still recording and survives finishing and export; deleting the meeting or letting retention expire also removes its saved research.
