# 01: Research lab and spoken-trigger answer card (tracer bullet)

**What to build:** Turning on Labs › Meeting research and saying the default phrase "let me take a look" during a recording opens a **research card** on the recording capsule showing the interpreted question, a working state, and a final answer from a dedicated read-only **research session** in OpenCode; closing, replacing, stopping the meeting, or turning the lab off clears the card, and nothing unsaved is stored.

**Blocked by:** None (can start immediately)

**Status:** done

- [x] Labs › Meeting research exists in the Meetings group with Dev audience, macOS-only availability, and off-by-default gating; stable builds and other OSes do not list, accept, or run it; the website labs catalog, Lab card/description, CLI/control keys, and policy lock behavior pass the existing Lab checks.
- [x] While the lab is off, no phrase matching, research threads, listeners, OpenCode requests, or card changes happen; triggers only act while a meeting is actively recording.
- [x] The default spoken phrase "let me take a look" matches only microphone-track entries ("You") and only newly appended text, word-aligned and case-/punctuation-insensitively, with a cooldown against repeated recognition; remote/system turns never trigger.
- [x] Text after the phrase in the same utterance becomes the explicit question; without it the request asks the agent to infer the open question from recent turns and the card header shows the interpreted question.
- [x] Requests include meeting metadata (title, app, calendar event/attendees when known) and bounded recent transcript context with timestamps, speaker labels, and newest turns marked as focus; answers are requested in the meeting transcript's language.
- [x] OpenCode V2 session API capabilities are verified against primary documentation and the running contract before building (session creation/title, prompt and final-answer reading, interrupt/cancel, read-only/plan mode or per-session tool allowlist). If read-only tool restriction cannot be enforced, stop and surface it as a blocker rather than granting full tool access.
- [x] One dedicated OpenCode **research session** per meeting is created lazily on the first trigger, titled `Hex research · <meeting title>`, reused by later triggers, and left in OpenCode history; it follows the most recently active OpenCode workspace; Hex connects only through existing service discovery and never starts, probes, or searches for an OpenCode binary.
- [x] Research runs are read-only: the per-session default-deny ruleset allows only local read/search (`read`, `glob`, `grep`, including files outside the workspace via `external_directory`) and read-only web tools (`webfetch`, `websearch`); sensitive env files (`*.env`, `*.env.*`) stay denied while `*.env.example` stays readable; all MCP tools and resources, writes, shell, subagents, and skills stay denied in the first pass, and no Hex-owned service connectors or embedding index are added.
- [x] The card appears on the existing recording capsule overlay in its saved corner/display without stealing focus, fits without clipping in any corner, scrolls bounded long answers, stays visible until Close/replacement/meeting stop (no auto-hide), and inherits the capsule's screen-share/capture exclusion and existing show-overlays-in-recordings opt-in.
- [x] The card shows the interpreted question header, a working state, the final answer, and Close; a new **research trigger** cancels/replaces an in-flight request and discards the previous unsaved answer, while meeting stop, lab off, and app quit cancel in-flight work and clear the card.
- [x] Unsaved research never appears in the transcript, notes, History, logs, exports, or meeting record.
- [x] Failure states show a clear card message without hanging: OpenCode not running/outdated, session creation or request failure, model failure, empty answer, timeout, and session disappearing mid-request; a later trigger retries/recreates the session. No transcript text, question, answer, or full source URL is written to logs or diagnostics.
- [x] The card follows the design system (Rune components/tokens, sentence case, "Hex" copy, translation keys across every language, AccessKit names and status role, reduced motion, at most one accent Primary action), with light/dark scenes/goldens updated.
- [x] Tests cover the research session/controller seam (phrase matching, context/question, session reuse/cancellation/reset), the capsule overlay rendering/exclusion/lifecycle, and the OpenCode adapter against the loopback fixture service.

## Closure

Implemented and reviewed through `f9ee585b`; final feature fixes landed through `76d4b232`. Acceptance verified on `feature/meeting-research` (full Linux verification recorded in `spec.md`).

Runtime fixes on `fix/research-reuse-and-external-read` (2026-12-21): reused sessions ignore a stale outcome while the next prompt is active until a new idle completion, and `external_directory` allows local reads outside the session workspace without widening the read-only ruleset; see `spec.md` runtime fixes.
