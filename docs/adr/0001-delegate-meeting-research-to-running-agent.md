# Delegate meeting research to the running agent

Live meeting research runs through a dedicated OpenCode session on the already-running OpenCode service: Hex captures the **research trigger** and meeting context, sends the context and question as a prompt, and renders the session's progress and answer on the **research card**. Research reads local docs and code through read/search tools (including files outside the session workspace through OpenCode's read-only `external_directory` permission) and read-only web tools. Hex starts no agent and owns no retrieval pipeline, connectors, or text embedding index in this version. One session is dedicated to each meeting; each request is read-only (no sending, posting, editing, issue creation, or file changes) enforced by a per-session default-deny ruleset that allows only local read/search and web reads. All MCP tools and resources stay denied in the first pass because the session API cannot classify read-only versus write-capable MCP tools; MCP access can be revisited only with a safe read-only allowlist path. If OpenCode cannot restrict a session's tools, that is surfaced as a blocker rather than silently granting full tool access.

## Considered Options

- **Hex-owned retrieval**: connectors for Slack, Confluence, GitHub and a local text embedding index over past meetings and docs. Rejected for now because it duplicates tools the agent already has connected, adds an embedding model and index to maintain, and Hex has no text embedding model today, while its existing meeting search already gives agents BM25/fuzzy recall.
- **Reusing the user's active OpenCode session**: rejected because it pollutes an unrelated work thread and cannot be kept read-only on its own.
- **Fresh stateless generation per trigger**: rejected because the one-shot generation API has no tool use or follow-up context.
- **Third-party MCP tools in the first pass**: deferred because the session API does not classify read-only versus write-capable MCP tools; default-deny keeps them blocked until an explicit safe allowlist exists.

## Consequences

- The feature requires a running OpenCode service and is limited to that agent's model, local read/search, and web reads on the first pass; no MCP tools or resources are reachable yet. It is opt-in and off by default.
- Research follows the agent's most recently active workspace unless the user pins a `Research workspace`; local reads/search may also read files outside that workspace through the read-only external-directory permission, while writes stay denied. When no workspace can be resolved, session creation fails with a clear workspace-unavailable error instead of falling back to OpenCode's default workspace.
- Sensitive env files (`*.env`, `*.env.*`) stay denied over the broad read allow while `*.env.example` stays readable.
- Transcript excerpts and questions leave the machine to the agent and whatever services its tools call, like OpenCode-written meeting notes already do.
- The per-meeting session stays visible in the OpenCode session list so its thread can be read or continued later; it is titled after the meeting (`Hex research · <title>`).
- A model can be chosen for research (default: OpenCode's own default); if the session API cannot select a model per session, research follows OpenCode's default.
