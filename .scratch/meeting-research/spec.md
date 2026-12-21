Status: implemented

## Problem Statement

During a recorded meeting, questions come up whose answers live in past Hex meetings, the codebase and docs, Slack, Confluence, GitHub issues, or other services already connected to the user's coding agent. Today the user has to stop following the conversation, switch to another app or agent, paste in context, and manually bring the answer back. Hex already captures the live transcript and shows a compact recording capsule (with a Radar alert card) over the call, but there is no low-friction way to turn the current conversation into an agent-backed lookup, see a streamed answer privately on the meeting overlay, and keep the useful answers with the meeting.

## Solution

Add an opt-in Labs feature, **Meeting research** (Meetings group, Dev audience, macOS first, off by default). While a meeting records, a **research trigger** — a configurable global shortcut or a configurable spoken phrase (default "let me take a look") heard on the local microphone track — sends bounded live context and the question to a dedicated **research session** in the already-running OpenCode service. That agent uses read-only local file reads/search (including files outside the session workspace) and read-only web tools to research an answer; all MCP tools and resources stay denied in the first pass, and sensitive env files (`*.env`, `*.env.*`) stay denied while `*.env.example` stays readable.

One **research card** attached to the recording capsule shows the interpreted question, friendly live progress lines, the streaming answer, and **research sources**. A new trigger cancels the in-flight request and replaces the card. The card offers Copy, Save, and Close; it stays until closed, replaced, or the meeting stops. Unsaved answers are ephemeral and never stored. Save is the explicit opt-in that records the question, answer, sources, time, and answering model/session with the meeting, where it appears in the Meetings detail and in Markdown exports and `hex meetings show --md` under `## Research`, following the meeting's retention and Trash. The overlay stays excluded from screen sharing and capture like the other meeting capsules, and research runs are read-only.

## User Stories

1. As a Hex user, I want a new Labs › Meeting research feature that is off by default, so nothing is matched, sent, or requested until I turn it on.
2. As a Hex user on macOS in a developer build, I want Meeting research listed under Meetings in Labs so I can enable it; on stable builds and other operating systems it is not listed, accepted, or run yet.
3. As a Hex user, I want research triggers to work only while a meeting is recording, so nothing is sent outside a meeting.
4. As a Hex user, I want a configurable global research shortcut that fires without bringing Hex or its capsule to the front, so I can look something up mid-call.
5. As a Hex user, I want the shortcut unbound until I choose one and refused when it conflicts with another active shortcut, so my existing shortcuts keep working.
6. As a Hex user, I want a configurable spoken trigger phrase (default "let me take a look") that starts research when I say it during a meeting, so I don't have to reach for the keyboard.
7. As a Hex user, I want the spoken phrase matched only on my microphone track and only on newly transcribed speech, with a cooldown, so remote participants or repeated transcript lines never trigger research and one utterance doesn't fire repeatedly.
8. As a Hex user, I want the spoken phrase matched word-aligned and case-/punctuation-insensitively like other spoken phrases in Hex, so "Let me take a look," matches while partial or embedded words don't; an empty or invalid configured phrase falls back to the default.
9. As a Hex user, I want words spoken after the trigger phrase in the same utterance ("let me take a look at the billing decision") to become the explicit research question.
10. As a Hex user who triggers with a shortcut or a bare phrase, I want the agent to infer the open question from the most recent turns, and the **research card** to show that interpreted question so I can tell what it is answering.
11. As a Hex user, I want a request to include the meeting metadata (title, app, calendar event when known) and a bounded recent transcript window with timestamps, speaker labels, and the newest turns marked as focus, capped to the agent's context so lookups stay fast and don't send more than needed.
12. As a Hex user, I want each meeting to have one dedicated **research session** in OpenCode, created lazily on the first trigger and titled `Hex research · <meeting title>`, reused by later triggers in the same meeting.
13. As a Hex user, I want that research session to remain visible in OpenCode's session list after the meeting so I can read the thread or continue chatting there later.
14. As a Hex user, I want the **research workspace** to follow my most recently active OpenCode workspace when the session is created, with an optional Meeting settings override to pin a folder or repository.
15. As a Hex user, I want an optional research model setting (`provider/model`), and when it is unset research uses OpenCode's own default model.
16. As a Hex user, I want research to use read-only local file reads/search (including files outside the session workspace) and read-only web tools, with all MCP tools and resources excluded on this first pass, so lookups cannot trigger writes or reach connected services through MCP.
17. As a Hex user, I want research runs constrained to read-only so they never send messages, post comments, create issues, edit files, or perform other writes; if Hex cannot restrict the session's tools, the feature must not silently run with full tool permissions.
18. As a Hex user, I want Hex to start with no MCP-based retrieval, no third-party service connectors, and no embedding index, so connected Slack/Confluence/GitHub search can be added later only once a safe read-only allowlist exists.
19. As a Hex user, I want clear failures when OpenCode isn't running or is outdated, session creation fails, the workspace is unavailable, the model fails, the agent returns no answer, or the request stalls or times out; Hex never starts or probes an OpenCode binary.
20. As a Hex user, I want friendly live status lines from the agent (for example, reading the workspace or searching the web) and answer text streaming in as it arrives, without a raw tool-call or log dump.
21. As a Hex user, I want a compact **research source** list showing service, title, and link where available, with links opening in my browser and no empty sources section when there are none.
22. As a Hex user, I want answers written in the same language as the meeting transcript.
23. As a Hex user, I want only one active research card: a new trigger cancels any in-flight request and replaces the card, discarding the previous unsaved answer.
24. As a Hex user, I want the card attached to the recording capsule in its saved corner and screen display, staying visible until I close it or the meeting stops, with no auto-hide or auto-collapse, and fitting without clipping while leaving the capsule usable.
25. As a Hex user, I want Copy, Save, and Close actions on the card: Copy copies the question, answer, and sources; Save is disabled until the answer finishes and then flips to "Saved"; Close dismisses the card. There is no free-text follow-up input in this version — triggering again is the follow-up.
26. As a Hex user, I want follow-up triggers to reuse the same research session so context and cached tool results carry over.
27. As a Hex user, I want closing, replacing, or stopping the meeting to discard unsaved research with no trace in the transcript, notes, History, logs, or exports.
28. As a Hex user, I want the research card excluded from screen sharing and screen recordings by default as far as the OS allows, reusing the meeting capsule's existing capture exclusion and existing opt-in to show overlays in recordings, because answers may contain internal information.
29. As a Hex user, I want Save on a live card to persist the question, answer, sources, timestamp, and answering model/session reference into the meeting's record while it is still recording — without clobbering the recorder's own updates — and to survive finish and export; a failed save leaves the card unsaved and shows an error.
30. As a Hex user, I want multiple **saved research** entries per meeting kept in trigger order.
31. As a Hex user, I want saved research shown in a Research section of the meeting detail with its question, answer, sources, and time, including while viewing a meeting that is still recording.
32. As a Hex user, I want exported Markdown to include a `## Research` section with saved entries (question, time, answer, sources) when the meeting finishes and on later Hex-owned export rewrites, omitted when there are none, while never overwriting user-edited exported Markdown under the existing ownership rules.
33. As a Hex user, I want `hex meetings show --md` to include the saved Research section so I and coding agents reading the CLI see it too.
34. As a Hex user, I want saved research to follow the meeting's retention and Trash, and meetings recorded before this feature (with no research field) to load unchanged.
35. As a Hex user, I want stopping the meeting or turning the lab off to cancel in-flight research and dismiss the card; while the lab is off no research threads, listeners, or OpenCode requests run.
36. As a Hex user, I want my phrase, shortcut, workspace, and model settings to persist backward-compatibly, each be reachable from `hex settings` and `/control`, and invalid values fall back safely (invalid phrase to the default; bad workspace/model handled without crashing).
37. As a Hex user, I want the card to follow Hex's design system: sentence case, "Hex" copy, Rune components and theme tokens, localized strings in every language, AccessKit names on every control, a status role for live updates, and at most one accent Primary action.
38. As a Hex user using a screen reader, I want the card controls focusable with names and the question, status, and answer announced, and I don't want the card to steal focus from my call app when it appears or updates.
39. As a Hex user, I want the card and sources to render correctly in light/dark themes and with Reduce Motion, and existing meeting capsule scenes/goldens updated where drawing changes.
40. As a Hex user, I want no transcript text, question, answer, or full source URL written into event logs or diagnostics; lifecycle logs stay bounded and errors are sanitized.
41. As a Hex user, I want the shortcut or phrase pressed outside an active recording or while the lab is off to do nothing.
42. As a Hex user, I want an OpenCode service or research session disappearing mid-request to fail the card cleanly and allow a later trigger to retry and recreate the session.
43. As a Hex user with an existing One-shot Notes model or Meeting shortcut configuration, I want those behaviors and settings to remain unchanged and no OpenCode work to happen while the lab is off or on by default.
44. As a Hex user, I want very long answers or large tool output to scroll within the card's bounds without growing the window off-screen or dumping raw output.
45. As a Hex user, I want source links opened only through the existing browser-open path when I click them, never fetched or executed by Hex itself.

## Implementation Decisions

### Labs and settings

- Add a new Labs feature, Meeting research, in the Meetings group with Dev audience, macOS-only availability, and off by default. Stable builds never list, accept, or run it. Regenerate the website's labs catalog after adding it; add the Lab card, description, and all localizations.
- Add meeting settings for the editable spoken phrase (default "let me take a look"), an optional global research shortcut, an optional research workspace folder, and an optional research model (`provider/model`). Every persisted setting gets a `hex settings` / control-registry key and the usual settings validation/access treatment. Empty or invalid phrases fall back to the default. Unset shortcut stays unbound; unset workspace follows the active agent workspace; unset model uses the OpenCode default.
- Register a new configurable shortcut slot and platform listeners for the research trigger, gated by the lab and Meetings, accepted only while a recording is active, conflict-checked against other active shortcuts, and wired so pressing it never activates Hex or steals focus from the call app. Keep existing shortcut behavior unchanged.
- Make the lab gate where the work starts: transcript phrase evaluation, research threads/requests, session creation, and shortcut action all do nothing while the lab is off or Meetings is unavailable. Turning the lab off cancels active research and clears the card.

### Trigger detection and research session orchestration

- Add a per-meeting research session/controller that observes the live transcript the recording capsule already reads and accepts explicit shortcut trigger events for the active meeting.
- Spoken trigger matching is evaluated only on microphone-track entries ("You") and only on newly appended text, word-aligned and case-/punctuation-insensitively like Hex's other spoken trigger phrases, with phrase validation and a fallback default. Use a cooldown so repeated recognition of the same utterance doesn't fire multiple requests; its key ignores trailing question words so revised trailing tokens within the cooldown don't refire. Text after the phrase in the same utterance becomes the explicit question; otherwise the question is inferred by the agent from the focus turns and displayed on the card.
- Build the agent context from meeting metadata (title, app, calendar event/attendees when present) and a bounded recent transcript window (speaker-labeled, timestamped, default containing roughly the last 15 minutes capped to a context budget, with the newest ~1 minute marked as focus). Include clear instructions: identify the open question if no explicit query was given, research it using read-only local file reads/search (including files outside the session workspace) and read-only web tools (with all MCP tools and resources excluded in the first pass), keep the answer concise in the transcript's language, and never take write actions.
- Keep one in-flight research request per meeting. A new trigger cancels/interrupts the previous request and replaces the card. The controller exposes card state transitions (interpreting/starting, progress lines, streaming answer, completed with sources, failed/timeout, saved) and a save command for completed results. Bounded overall deadline; cancellations on new trigger, meeting stop, lab off, and app quit. No work runs on the UI thread.
- Turning the lab off resets detector state so re-enabling mid-meeting doesn't replay old transcript lines as new triggers. Trigger only while the meeting is actively recording; ignore idle/transcribing/stopping states.

### OpenCode research agent adapter

- Use the existing OpenCode loopback service discovery and authenticated HTTP client — never start, search for, or probe an OpenCode binary. Missing/outdated services produce the standard user-facing messages on the card.
- Verify the current OpenCode V2 session API against primary documentation and the running contract before building: session creation/title, reading/streaming session messages or parts for progress and final answer, interrupt/cancel, per-session model selection, and a read-only/plan agent mode or per-session tool allowlist. Do not guess; record any compatibility facts the integration depends on.
- The research session is created lazily per meeting, titled `Hex research · <meeting title>`, and reused by every trigger in that meeting. It remains in OpenCode's history after the meeting.
- Resolve the research workspace when the session is created: the configured override when set, otherwise the directory of the most recently active OpenCode session/workspace by latest activity (`max(viewed, updated)`). Pass the workspace directory when creating/using the session; if no workspace can be resolved, fail clearly with workspace unavailable. Local reads/search may also read files outside that workspace through the read-only `external_directory` permission; only paths the agent can read are searched and writes stay denied.
- If a research model setting is set, request that model on the session/prompt; if the session API cannot select a model per session, fall back to OpenCode's default model and surface that limitation.
- Read-only enforcement is a hard requirement: use OpenCode's read-only/plan agent mode or per-session tool allowlist so mutating tools (sends, posts, edits, issue creation, file writes) are unavailable. The session ruleset allows local read/search to cross the workspace boundary through `external_directory` without granting edits, shell, or MCP access. Keep sensitive env files (`*.env`, `*.env.*`) denied over the broad read allow while `*.env.example` stays readable. If OpenCode cannot restrict a session's tools, stop and surface this as a blocker rather than shipping prompt-only enforcement or silently granting full tool access.
- Extract friendly progress lines and final text from the session's messages/parts (mapping tool activity to short user-facing status like querying past meetings, searching a connected service, reading the workspace) and parse a trailing Sources list into structured source entries (service, title, optional URL). If no structured sources are found, show the answer and omit the sources section. Never pass raw logs/tool payloads to the card or logs.
- Error mapping covers: OpenCode not running, outdated service, session creation failure, missing/unreadable workspace, model unavailable/failure, empty answer, request timeout, and session disappearing mid-request. A later trigger retries and may recreate the session. Provide Copy-safe plain text and never write transcript content, questions, answers, or full URLs to event logs/diagnostics.

### Research card overlay

- Extend the existing recording capsule overlay with the research card state rather than adding a separate overlay window, so it shares the capsule's saved corner/display, non-activating behavior, docking/placement, lifecycle, and existing capture-exclusion option (`exclude_from_capture` following the existing show-overlays-in-recordings opt-in, which defaults to hidden from OS screen share/capture and Hex captures where supported).
- One active card tied to the recording meeting. It appears beside/attached to the recording pill independent of the pill's hover-expanded panel, resizes the capsule window to fit without clipping in any corner/display, keeps the pill usable, and scrolls long answers within a bounded height.
- Card contents and states: interpreted question header, friendly status lines during work, streaming answer, final compact sources list with clickable links opening through the existing browser-open path, errors/timeout with clear message, and actions Copy, Save, Close. Save is disabled until the answer completes, shows progress/failed state if writing fails, and flips to "Saved" once persisted. Copy copies the question, answer, and sources with copied feedback.
- Lifecycle: stays visible until Close (button or Escape while the card/overlay is focused), replacement by a new trigger (which cancels the in-flight request), or the meeting stopping. No auto-hide/collapse, no free-text follow-up box, no card history. Closing/replacing discards unsaved content; saved entries remain readable in the meeting detail.
- Design-system compliance: Rune components/tokens from the theme, sentence case, "Hex" in copy, no color literals or off-scale spacing, localized strings across every language, AccessKit names on controls and a status role for the live card, no focus stealing, max one accent Primary action, reduced-motion-friendly transitions, and updated snap scenes/goldens wherever the card changes what the window draws.

### Saved research, meeting detail, and Markdown

- Add an additive, backward-compatible list of saved research entries to the meeting record/manifest: question, answer, sources (service, title, optional URL), created timestamp, answering model reference, and research session reference. Older manifests without it read as empty and continue saving unchanged; entries are omitted from serialized output when empty.
- Saving is atomic and coordinated with the active recorder/other meeting writers (using the existing meeting write ownership/claim conventions, or routing through the recorder/controller when it owns the manifest during a recording) so a live save never clobbers simultaneous manifest updates. A failed save leaves the entry unsaved with an error on the card. Supports multiple entries in trigger order while recording and after.
- Extend the Meetings detail data model and view with a Research section listing saved entries (question, answer, sources with links, time) in order, including for an in-progress meeting when viewed in the pane. Update pane fixtures and all localizations.
- Extend the exported Markdown document renderer and the `hex meetings show --md` renderer with a `## Research` section (omitted when there are no saved entries) containing each saved entry's question, time, answer, and sources. Both the initial finish export and later Hex-owned export rewrites (notes regeneration, tag/rename rewrites) include saved research and keep using the existing ownership/hash checks so user-edited files are never overwritten. `hex meetings show --json` contract stays unchanged unless additive fields are needed without breaking existing consumers.
- Saved research lives inside the meeting folder/record, so retention expiry, `hex meetings delete`/Trash, and folder moves carry it automatically; exported Markdown keeps existing expiry behavior. No new separate research file in the user's documents folder.

### Cross-cutting

- No Hex-owned Slack/Confluence/GitHub connectors, no text embedding model or semantic index, and no MCP tools or resources in this first pass; research reads local docs/code (including files outside the session workspace through the read-only `external_directory` allow) and read-only web results. The per-session ruleset stays default-deny and allows only local read/search and web reads, with `external_directory` allowing reads outside the workspace, `*.env`/`*.env.*` denied and `*.env.example` allowed; writes, shell, and MCP access stay denied.
- Preserve existing privacy rules: never log transcript excerpts, questions, answers, or full URLs; no network calls from Hex other than to the loopback OpenCode service; read-only enforcement and default screen-share hiding are deliberate boundaries.
- Keep files within the repo's code-shape limits; keep existing notes, chapters, Radar, shortcut, and meeting export behavior intact.

## Testing Decisions

Good tests here exercise observable behavior at the agreed seams, not private implementation details: given transcript updates, trigger events, settings, and a fake research agent or loopback fixture, assert user-visible card state transitions, OpenCode requests, saved meeting records, exported/show Markdown output, and gating. No test touches a real microphone, plays live audio, starts a real OpenCode process, or calls external services.

- **New seam — meeting research session/controller:** test the research session orchestrator with synthetic transcript batches, a deterministic clock, settings snapshots, and an in-memory fake research-agent port. Cover microphone-only phrase matching, word alignment/case/punctuation, new-text-only evaluation, cooldown, trailing words as explicit query, inferred-question header, context window bounds/focus, meeting metadata inclusion, lazy session reuse per meeting, new-trigger cancellation/supersede, bounded timeout, error states, stop/lab-off cancellation/reset, Save completion gating, and no work when lab off. Prior art: meeting Radar session/detector tests and the voice-prompt spoken phrase tests.
- **Existing seam — Rune capsule overlay runtime and replay/snapshot harness:** render and interact with the research card through actual capsule state: interpreted question, status lines, streaming answer, sources and link actions, Copy/Save/Close, Save disabled until complete and Saved state, no auto-hide, layout/window sizing, label/question text, accessibility names/status role, i18n coverage, reduced motion, light/dark snap scenes/goldens, and that the capsule overlay keeps capture exclusion enabled/following the existing overlays-in-recordings opt-in. Prior art: Radar alert-card end-to-end capsule test and capsule replay/snapshot fixtures.
- **Existing seam — meeting record, Markdown export, and read-only CLI readers:** round-trip saved research entries in the meeting manifest (old manifests read empty), saving while recording alongside concurrent recorder manifest updates, save failure leaving unsaved state, multiple entries in order, Research section rendering in the Meetings detail fixtures, exported Markdown `## Research` on finish and later notes/tag/rename rewrites without overwriting user-edited files, `hex meetings show --md` inclusion, omission when empty, and retention/Trash following the meeting folder. Prior art: notes/tags/chapter export and export-ownership tests plus transcript CLI tests.
- **Existing seam — OpenCode loopback fixture service:** contract-test the concrete OpenCode adapter against a fake loopback service for session creation/title, workspace directory, optional model request, read-only/plan mode or tool allowlist request, streaming progress/final answer reads, sources extraction, cancellation/interrupt, missing/outdated service errors, and retry after session loss. Prior art: existing generation and router OpenCode loopback fixture tests.
- **Existing seam — Labs, settings, control, CLI, and shortcut suites:** cover the new Lab descriptor (Meetings group, Dev audience, macOS only, off by default), settings persistence/backward compatibility, each new setting's CLI/control key, phrase validation fallback, shortcut slot validation/conflict behavior and macOS-only gating, policy locks, website labs catalog regeneration, i18n/accessibility checks, and `scripts/check` coverage. Prior art: existing Lab registry/site checks, settings persistence/control tests, and shortcut slot tests.

## Out of Scope

- All MCP access in research sessions on this first pass: third-party MCP tools/resources (Slack, Confluence, GitHub, etc.) and Hex's own MCP tools are denied by the default-deny ruleset until a safe read-only allowlist path exists; also out are Hex-owned service connectors and any text embedding/semantic search model or index.
- Starting, installing, probing, or managing OpenCode or its MCP configuration.
- Research outside an active meeting recording, proactive/automatic research without a trigger, multiple simultaneous cards or a queued request list, free-text follow-up input, card history, or an "open in OpenCode" action.
- Automatic saving, unsaving/deleting/editing saved research, attaching saved research to notes or summaries, or a separate research file in the documents folder.
- Searching, ranking, or adding MCP tools for saved research in this version (saved entries are readable through the exported Markdown and `hex meetings show --md`), and new fields in `hex meetings show --json` / MCP responses.
- Windows and Linux support (macOS first); new platform-specific screen-share exclusion mechanisms beyond the existing capsule overlay's capture exclusion.
- Per-meeting workspace pickers, multiple research workspaces, or changing a live session's workspace mid-meeting; the override setting plus most-recently-active workspace is the whole v1 policy.
- Cleaning up or deleting research sessions from OpenCode history when a meeting ends; research sessions remain ordinary OpenCode sessions.
- Model/provider selection beyond the single optional research model setting/OpenCode's default, and translating answers into languages other than the meeting transcript's language.

## Further Notes

- Respect the glossary terms (**research trigger**, **research request**, **research card**, **research session**, **research source**, **saved research**, **research workspace**) and the three ADRs for this area: delegate research to the running agent (no Hex connectors/embeddings, one read-only session per meeting), research is ephemeral until explicitly saved, and the research overlay is hidden from screen sharing by default.
- The existing meeting capsule overlay already supports screen-share/capture exclusion via its overlay options; reuse it rather than introducing a new OS-specific exclusion path.
- OpenCode capability verification is part of the work, not an assumption: if read-only tool restriction cannot be enforced, that is a blocker to raise before shipping; per-session model selection is the only agreed fallback (to OpenCode's default).
- Existing settings persistence rules apply: backward-compatible JSON, omit unset optional fields appropriately, invalid values default in memory and never block launch, and every persisted setting has a `hex settings` key. Existing Labs gating, design-system, accessibility, localization, and golden-update rules in the repo apply.
- The workspace currently has the glossary, ADRs, and agent-skill setup docs uncommitted on `dev`; they should land on the feature branch alongside the implementation/spec work per the repo workflow.

## Closure

Implemented on `feature/meeting-research` (feature HEAD `76d4b232`): tickets 01–06 done, ticket 07 `wontfix`.

Final local verification (Linux, 2026-12-20, `HEX_NO_AUDIO=1`, `--test-threads=1`, `VK_ICD_FILENAMES=/usr/share/vulkan/icd.d/lvp_icd.json`):

- `cargo fmt --all --check`, `python3 scripts/code-shape.py --check`, and Nix pin checks passed.
- `cargo clippy --locked --workspace --all-targets --features onnx-benchmark` passed with only the two pre-existing baseline lints allowed (`clippy::manual_range_contains`, `clippy::field_reassign_with_default`).
- Workspace tests: 4861 passed, 2 failed, 32 ignored. Both failures are the pre-existing environment connection-reset failures in `local_api::text_processing::tests::{a_malformed_request_is_invalid,the_gates_match_transcriptions}` (their `src/local_api/processing.rs` and `text_processing.rs` blobs are identical to base `4f0d7bc5`). No feature-caused failures.
- macOS and Windows builds/tests were not run in this Linux environment.

## Windows support

Windows support was ported on `ticket/08-windows-support` (2026-12-21): Labs › Meeting research now lists for macOS and Windows developer builds (still Dev audience, off by default, stable builds excluded). Windows uses the shared settings rows, model picker, folder dialog, and a global shortcut gated to active recordings, plus WSL workspace mapping and capsule window sizing for the research card. Windows escape focus is available in developer builds launched with the lab on; lab-off launches and stable builds keep non-activating capsules (`KeyPolicy::None`) while Close remains available, and changing the lab after launch needs a restart for capsule focus to follow it. See ticket 08 and `docs/windows.md`.

## Runtime fixes

A follow-up on `fix/research-reuse-and-external-read` (2026-12-21) fixed two
bugs found in live Windows testing against OpenCode 2.6.4:

- Reused research sessions now wait for the just-queued prompt's own
  completion: `outcome` must be present; if either `busy` or `idle` is
  present, `idle` must be present and (when `busy` is present) `idle >= busy`;
  and a matching outcome needs a newer `idle` than the pre-prompt baseline
  (the legacy `updated` fallback applies only when both `busy` and `idle` are
  absent). A stale `succeeded` or `failed` outcome while the new run is active
  no longer finishes or fails the card with `EmptyAnswer` or `ModelFailed`.
- The ordered default-deny ruleset appends
  `{ action: "external_directory", resource: "*", effect: "allow" }` so
  read-only local `read`/`glob`/`grep` can reach files outside the session
  workspace, while the `*.env`/`*.env.*` read denies and all write, shell, and
  MCP restrictions remain unchanged. Read-back verification still checks the
  exact ordered ruleset.

The prompt wording, loopback fixture regression tests, and
`docs/opencode-compatibility.md` session contract were updated with the fixes.
