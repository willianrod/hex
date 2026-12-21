# 08: Windows support for Meeting research

**What to build:** Port the completed Meeting research feature (tickets 01–06) to Windows while keeping macOS behavior unchanged: Labs availability, shortcut recording/config/trigger, shared settings/model picker, capsule window sizing and Escape behavior, WSL workspace mapping, tests, and docs.

**Blocked by:** 01–06 — Meeting research feature complete

**Status:** done

- [x] Labs › Meeting research lists for macOS and Windows developer builds (off by default, stable builds excluded), with updated feature OS declarations, descriptions, CLI/control/access gating, labs tests, and docs; website catalog remains unchanged for this Dev lab.
- [x] Windows shortcut is configurable and savable through Settings and `hex settings`, accepts a keyed chord, reserves conflicts on macOS and Windows, and is registered by the Windows listener only while the lab and Meetings are available; the hook consumes and fires it only while a meeting actively records (inert lab-off/stable/idle, passed through outside recording), leaving the existing Meeting shortcut unchanged.
- [x] Windows Meetings settings show the shared research phrase, shortcut, workspace folder picker, and research model picker rows; workspace requests use the Windows folder panel and errors surface as a localized status; research workspace overrides validate as absolute existing readable folders.
- [x] Windows capsule fits account for the research card across recording pill, card-only, call-ended, automatic-start, reminder, and offer states; escape closes the focused card in developer builds with the lab on at launch, while lab-off launches/stable builds keep the capsules non-activating (`KeyPolicy::None`) and Close remains usable. Because Rune fixes the key policy per overlay at launch, changing the lab after launch needs a restart for capsule focus to follow it.
- [x] WSL OpenCode services receive a pinned Windows research workspace converted through the distribution's automount root (`C:\repo` → `/mnt/c/repo`), non-WSL services keep the Windows path, and active-workspace lookup keeps the server-provided path.
- [x] Tests cover feature OS gating, shared/Windows shortcut configuration and trigger gating, Windows preview settings/picker/recorder rows, folder choice/error handling, window fit decisions, and loopback/WslHome workspace mapping; docs (`docs/windows.md`, `docs/opencode-compatibility.md`, `docs/design-system.md`, `docs/cli.md`) updated.

## Closure

Implemented on `ticket/08-windows-support` (2026-12-21). Verified on Linux with `cargo fmt --all --check`, `python3 scripts/code-shape.py --check`, workspace clippy with only the two pre-existing baseline lints allowed (`clippy::manual_range_contains`, `clippy::field_reassign_with_default`), the research/capsule/settings/control/panes/opencode targeted tests, and the workspace test suite (4871 passed, 1 failed, 32 ignored; the failure is the pre-existing environment connection-reset in `local_api::text_processing::tests::a_malformed_request_is_invalid`). Windows-only `cfg` branches were audited statically because this environment has no Windows Rust target; Windows/macOS target compilation and runtime smoke checks remain to be run on their hosts.
