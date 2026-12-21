# 04: Research workspace and model settings

**What to build:** The user can optionally pin the **research workspace** folder and choose a research model; when unset, the research session follows the most recently active OpenCode workspace and uses OpenCode's default model.

**Blocked by:** 01 — Research lab and spoken-trigger answer card (tracer bullet)

**Status:** done

- [x] An optional research workspace setting is persisted in meeting settings with a folder control in Meetings settings, its `hex settings` / control key, and backward-compatible JSON; clearing it restores follow-active behavior.
- [x] An optional research model setting (`provider/model`) is persisted with a Meetings settings row/control using existing model-picker patterns and a `hex settings` / control key; empty or invalid selections fall back safely without crashing.
- [x] Research session creation resolves the configured workspace override when set, otherwise the directory of the most recently active OpenCode session/workspace; the workspace is chosen when the per-meeting session is created, and an unreadable/missing workspace shows a clear card error without hanging.
- [x] A set research model is requested on the research session/prompt when the API supports it; if the session API cannot select a model per session, research falls back to OpenCode's default and that limitation is surfaced. Model unavailable/failure shows a clear card error, and the answering model reference is available to later Save.
- [x] New settings rows, translations, accessibility names, and affected scenes/goldens are complete; tests cover persistence/CLI keys, workspace follow/override/error resolution, model request/default fallback/error, and confirm existing Notes model behavior is untouched.

## Closure

Implemented and merged in `ed950950`; final feature fixes landed through `76d4b232`. Acceptance verified on `feature/meeting-research` (full Linux verification recorded in `spec.md`).
