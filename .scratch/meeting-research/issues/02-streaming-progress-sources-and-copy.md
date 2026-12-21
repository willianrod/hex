# 02: Streaming progress, sources, and Copy on the research card

**What to build:** The **research card** streams friendly agent progress lines and answer text as the agent works, shows a compact clickable **research source** list when available, and lets the user copy the complete result.

**Blocked by:** 01 — Research lab and spoken-trigger answer card (tracer bullet)

**Status:** done

- [x] While research runs, the card shows short friendly progress lines derived from agent activity (such as reading the workspace or searching the web) without raw tool-call or log dumps.
- [x] Answer text streams or appends into the card as the session produces it and settles into a final state when complete.
- [x] A trailing sources list in the agent's response is parsed into structured **research sources** (service, title, optional link); the card shows a compact list with links opening in the default browser through the existing open path; missing/empty sources omit the section, and unparsed source text remains readable.
- [x] Copy copies the interpreted question, final answer, and sources as readable text with copied feedback; it works once the answer completes and Hex itself never fetches or executes source links.
- [x] Long answers and source lists scroll within the card's bounded height and the capsule window still fits in every corner/display without clipping.
- [x] Loopback fixture tests cover progress extraction, streaming answer assembly, sources parsing/edge cases, and the copy payload; capsule overlay tests cover streaming rendering, source links, Copy action/feedback, accessibility, translations, and updated scenes/goldens.
- [x] Read-only enforcement, cancellation/supersede/meeting-stop/lab-off cleanup, timeout/error handling, and unsaved-ephemeral behavior from ticket 01 still hold while a stream is in flight.

## Closure

Implemented and merged in `91ff1e3c`; final feature fixes landed through `76d4b232`. Acceptance verified on `feature/meeting-research` (full Linux verification recorded in `spec.md`).
