# 05: Save research to the meeting record and Meetings detail

**What to build:** Completed research can be saved from the card into the meeting's record and appears in a Research section of the Meetings detail, while unsaved research stays ephemeral.

**Blocked by:** 01 — Research lab and spoken-trigger answer card (tracer bullet); 02 — Streaming progress, sources, and Copy on the research card

**Status:** ready-for-agent

- [ ] The card gains a Save action disabled until the answer completes; saving persists the question, answer, sources, created timestamp, answering model reference, and research session reference into the meeting record. On success the action flips to "Saved" and the card stays readable; a failed save leaves it unsaved with a clear error.
- [ ] **Saved research** is stored in an additive, backward-compatible list on the meeting record: older manifests read empty and continue saving unchanged, an empty list is omitted when serializing, and multiple entries keep trigger order.
- [ ] Saving during an active recording is atomic and coordinated with the active recorder and other meeting writers so it never clobbers concurrent record updates; save only works for a completed answer; no save occurs while the lab is off.
- [ ] Unsaved, closed, replaced, stopped, or lab-off research is never written to the transcript, notes, History, logs, exports, or meeting record.
- [ ] The Meetings detail has a Research section showing saved entries in trigger order with question, answer, source links, and time, including for a meeting that is still recording when viewed in the pane; the detail refreshes after a live save.
- [ ] Saved research follows the meeting folder through retention expiry, `hex meetings delete`/Trash, and other folder moves; exported Markdown changes are left to ticket 06.
- [ ] Copy/Close and all card layout/action states still work with Save added; controls are localized and accessible; affected scenes/goldens are updated.
- [ ] Tests cover manifest round-trip/old-manifest compatibility/ordering, live save during recording without losing recorder updates, save failure state, ephemerality of unsaved research, retention/Trash behavior, and Meetings detail fixture rendering.
