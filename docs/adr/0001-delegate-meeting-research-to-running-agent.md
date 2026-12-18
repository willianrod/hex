# Delegate meeting research to the running agent

Live meeting research runs through a dedicated OpenCode session on the already-running OpenCode service: Hex captures the **research trigger** and meeting context, sends the context and question as a prompt, and renders the session's progress and answer on the **research card**. Slack, Confluence, GitHub issues, docs, the codebase, and past meetings come from whatever the agent already has connected — its MCP servers, its workspace, and Hex's `hex mcp` meeting tools. Hex starts no agent and owns no retrieval pipeline, connectors, or text embedding index in this version. One session is dedicated to each meeting; each request is read-only (no sending, posting, editing, issue creation, or file changes) and uses OpenCode's read-only/plan agent mode or per-session tool allowlist where available. If OpenCode cannot restrict a session's tools, that is surfaced as a blocker rather than silently granting full tool access.

## Considered Options

- **Hex-owned retrieval**: connectors for Slack, Confluence, GitHub and a local text embedding index over past meetings and docs. Rejected for now because it duplicates tools the agent already has connected, adds an embedding model and index to maintain, and Hex has no text embedding model today, while its existing meeting search already gives agents BM25/fuzzy recall.
- **Reusing the user's active OpenCode session**: rejected because it pollutes an unrelated work thread and cannot be kept read-only on its own.
- **Fresh stateless generation per trigger**: rejected because the one-shot generation API has no tool use or follow-up context.

## Consequences

- The feature requires a running OpenCode service and is limited to that agent's model, tools, and MCP connections; it is opt-in and off by default.
- Research follows the agent's most recently active workspace unless the user pins a `Research workspace`; only workspaces the agent can read are searched.
- Transcript excerpts and questions leave the machine to the agent and whatever services its tools call, like OpenCode-written meeting notes already do.
- The per-meeting session stays visible in the OpenCode session list so its thread can be read or continued later; it is titled after the meeting (`Hex research · <title>`).
- A model can be chosen for research (default: OpenCode's own default); if the session API cannot select a model per session, research follows OpenCode's default.
