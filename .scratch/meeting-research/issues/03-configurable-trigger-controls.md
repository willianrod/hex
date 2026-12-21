# 03: Configurable trigger controls: spoken phrase and global shortcut

**What to build:** The user can edit the spoken **research trigger** phrase and optionally bind a global research shortcut in Meetings settings and `hex settings`; both triggers start the research flow only during an active recording.

**Blocked by:** 01 — Research lab and spoken-trigger answer card (tracer bullet)

**Status:** done

- [x] A persisted research phrase setting defaults to "let me take a look", is editable in Meetings settings and through its `hex settings` / control key, persists backward-compatibly, and falls back to the default when empty or invalid; changes affect subsequent triggers.
- [x] A new configurable research shortcut slot/target is wired through platform shortcut registration and validation (macOS-gated; other OS targets compile cleanly), unbound by default, recordable/editable in settings and `hex settings` / control, conflict-checked against other active shortcuts, active only while the lab and Meetings are on and a meeting is recording, inert outside a recording or while the lab is off, and never activates Hex or steals focus from the call app.
- [x] Spoken phrase matching applies only to microphone-track new text and keeps its validation/fallback/cooldown behavior; the shortcut has no trailing query and drives the same inferred-question flow; both triggers reach the same per-meeting research session, and a new trigger cancels/supersedes an in-flight request.
- [x] Existing Meeting shortcut, Notes model, and dictation spoken trigger settings and behavior remain unchanged.
- [x] Settings rows/controls, translations, accessibility names, and affected scenes/goldens are complete; tests cover phrase validation/fallback/matching, settings persistence/CLI keys, shortcut slot rules/conflicts/platform gating, and trigger behavior while idle, recording, and lab off.

## Closure

Implemented and merged in `e45cf3bb`; final feature fixes landed through `76d4b232`. Acceptance verified on `feature/meeting-research` (full Linux verification recorded in `spec.md`).
