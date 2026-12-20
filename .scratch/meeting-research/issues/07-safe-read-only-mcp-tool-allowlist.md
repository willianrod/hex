# 07: Safe read-only MCP tool allowlist for research sessions

**What to build:** Determine and, if safely possible, enable a per-session way for a **research session** to use read-only tools from the user's connected MCP servers (Slack, Confluence, GitHub, etc.) while keeping the strict default-deny ruleset and blocking every write-capable or unclassified MCP tool. If the OpenCode session/permissions API cannot safely restrict or classify MCP tools, document the finding and report the blocker instead of widening permissions.

**Blocked by:** 01 — Research lab and spoken-trigger answer card (tracer bullet)

**Status:** wontfix

_Deferred past the first pass (2026-12-18): the first pass keeps research strictly read-only with all MCP tools and resources out. Revisit only when a safe per-session read-only allowlist path is available._

- [ ] Verify from primary OpenCode docs/source and a running service how per-session permissions can target individual MCP tools or tool patterns (names, server-qualified patterns, or metadata), and whether read-only versus write-capable MCP tools can be distinguished safely.
- [ ] Keep the default-deny baseline: no broad MCP wildcard, no unclassified third-party MCP tool, and no write action (message send, comment, issue creation, file edit) can become reachable through the research session.
- [ ] If a safe mechanism exists, implement explicit read-only MCP tool allowlisting for research sessions (explicit named tools or a verified safe selector, never defaulting to all MCP tools), wire any required settings/CLI key and persistence, and cover it with loopback fixture tests and compatibility documentation.
- [ ] If no safe mechanism exists in the current OpenCode contract, record the capability gap and required OpenCode change/fallback in the compatibility notes and report the blocker rather than granting generic MCP access.
- [ ] Confirm the research session's existing allowed set (local read/search, web reads, with `*.env`/`*.env.*` denied and `*.env.example` allowed), read-only enforcement (all MCP tools and resources stay denied), and existing ticket 01 behavior remain unchanged where no MCP tools are configured.
