# OpenCode V2 Compatibility

## Reference Baseline

Hex targets the OpenCode V2 HTTP service contract ([official V2 API reference](https://opencode.ai/v2/docs/api/), verified from OpenCode commit [`6c392355`](https://github.com/anomalyco/opencode/tree/6c392355dd6c4f15889d28273c6e3dbf69c4548c) onward across loopback registration, catalog reads, and generation with 1 MB JSON bodies, cancellation, and deadline expiry).

## Integration Contract

Hex never runs an OpenCode executable, never starts or restarts the service,
and never searches for or probes an installed CLI. It only talks to an already
running service (`src/desktop/opencode_service.rs`):

- It reads the bounded registration `service.json` (the stable, beta and dev
  channels), then other channels' `service-<channel>.json`, in
  `$XDG_STATE_HOME/opencode`, else `~/.local/state/opencode`; OpenCode uses the
  same path on Windows. On macOS and Linux the file must be a regular file the
  user owns with no group or other permissions.
- On Windows, with Labs › OpenCode in WSL on, it also reads the default WSL
  distribution's registration at `<home>/.local/state/opencode` through
  `\\wsl.localhost\`, or `\\wsl$\` on an older Windows 10; a WSL service that
  answers `/api/info` is used ahead of a Windows one, and the Windows service
  is used when WSL answers nothing. `HKCU\Software\Microsoft\Windows\CurrentVersion\Lxss`
  is read on every lookup; a remembered home is reused only while its
  `DistributionName` and `DefaultUid` still match, otherwise the home is
  rebuilt from that distribution's `/etc/passwd` (at most 1 MiB, and only the
  default distribution). With the lab on, every lookup also looks in WSL even
  when a Windows service is healthy, waiting up to 3 s for it, and that read
  can start the WSL VM. One lookup runs at a time on a shared helper thread
  with a fixed 3 s discover budget; when Windows already confirmed a service,
  the WSL lookup is capped at that 3 s (or the caller's smaller remaining
  budget), so a cold distribution can't hold a rewrite or Annotate's send. Its
  starter waits for its own remaining deadline or Escape; a joiner waits at
  most the smaller of its own budget and the cap minus the lookup's age, and
  returns "OpenCode isn't running" at once once that lookup is older than the
  cap. A timeout or cancel never aborts the
  shared lookup. A lookup that used its full cap without finding a service
  pauses new lookups for 10 s. The cached home is dropped when its state
  directory can't be read, when the default distribution or uid changes, and
  on the next search that runs with the lab off. A scoped request to a WSL
  service that fails (a transport error or 404) forgets the workspace so the
  next one retries creating it. WSL2 forwards loopback, so the registered URL
  is dialed as registered. No `wsl.exe` runs, and passwd contents and passwords
  are never logged. `XDG_STATE_HOME` inside WSL is not read, and a home absent
  from `/etc/passwd` (LDAP/SSSD) is not found.
- Annotate's capture router (`crates/router`) reaches OpenCode through the
  same Windows discovery. With the lab on and a WSL service, its local
  requests and session reads go through that service. The prompt's recorded-at
  line names the capture folder as the Linux server sees it (`X:\a\b` →
  `/mnt/x/a/b`, following `/etc/wsl.conf`'s `[automount]` root and its
  `enabled = false`), and the summary header names the same path. Annotate's
  Copy and Paste keep the Windows header and add an "Open the folder at …"
  line with that path. When
  WSL answers nothing, a native Windows service or a discovery that found none
  leaves the router's own `service.json` and loopback path unchanged, and with
  the lab off nothing changes.
- The registration's `url` must be loopback `http://` (`localhost`, `0.0.0.0`
  and `::` are reached through loopback); anything else is refused.
- `GET /api/info` with the registration's password (HTTP Basic, user
  `opencode`) must answer with the registered `pid` (and `version`, when
  registered). Otherwise the registration is stale and OpenCode isn't running.
- Requests are HTTP/1.1 over `TcpStream`; content-length and chunked answers are
  decoded, bounded to 16 MiB, and every wait observes the caller's deadline and
  cancellation. Credentials never reach diagnostics.

When no service answers, features report "OpenCode isn't running" and link to
the OpenCode docs; Hex starts nothing.

Hex reads `/api/model` and `/api/model/default` through authenticated HTTP, avoiding
large piped CLI responses. It supplies `x-opencode-directory` for its Application
Support workspace; a service found in WSL gets a Linux workspace instead
(`<home>/.local/share/hex/opencode`), because a Windows path is relative to a
Linux server. Model selections use the catalog's `id`, not the upstream
provider's `modelID`. Available text-output models remain selectable regardless
of release status, including alpha and beta. Selecting a thinking variant for the
floating default saves the resolved catalog model alongside it; existing explicit
model selections are preserved.

One-shot generation accepts a prompt and optional model reference and returns
`data.text`. Current OpenCode serves it at `/api/experimental/generate/text`
(with `/api/experimental/generate` as a deprecated alias); Hex falls back to
`/api/experimental/generate` and then the older `/api/generate` only when the
server answers a route with an untagged HTTP 404, within the same generation
deadline. OpenCode can answer "Model not found" or "Model unavailable" while a
workspace it evicted when idle boots again, whether or not the request names a
model; Hex waits briefly and asks once more within the same deadline. It is stateless and uses the server's base configuration, not the
catalog request's directory header. Existing saved selections whose catalog and
upstream IDs match need no migration. Previously broken alias selections can be
fixed by reselecting the model; Hex does not guess an ID migration.

## Session research contract

Live meeting research (Labs › Meeting research, macOS and Windows developer
builds) uses OpenCode's V2 session API through the same verified loopback
registration and authenticated HTTP transport above, never starting or
probing anything:

- `POST /api/session` with `title: "Hex research · <meeting title>"`,
  `agent: "plan"`, a `location.directory`, an optional `model` `Model.Ref`
  (`{providerID, id}`), and a per-session `permissions` ruleset applied over
  the agent's rules. `location.directory` is the saved `Research workspace`
  override when set — Hex checks it is an absolute, existing, readable folder
  before any request and fails with `WorkspaceUnavailable` otherwise — and
  otherwise the most recently active OpenCode workspace by latest
  `max(viewed, updated)`. A WSL service receives a pinned Windows folder as
  the distribution's Linux path through its `[automount]` root (`C:\repo` →
  `/mnt/c/repo` by default; a path outside a mounted drive fails with
  `WorkspaceUnavailable`), while a Windows service keeps the drive-form
  Windows path without canonicalize's `\\?\` prefix; the active workspace
  comes from OpenCode's own session list and is already a server-side path.
  A configured `meetings.research_model`
  (`provider/model`) is sent as `model` on session creation; blank or
  malformed values are omitted so OpenCode's default model answers, and a
  model/unsupported-model error or failed outcome surfaces as the card's model
  failure. The ruleset denies
  every action first and allows only read-only local file reads/search
  (`read`, `glob`, `grep`) and read-only web tools (`webfetch`, `websearch`),
  plus an `external_directory` allow (`resource: "*"`) appended after the
  existing allows so local read/search tools can also reach files outside the
  session workspace. Edits,
  shell, subagents, skills, and all MCP tools and resources stay unavailable
  in this first pass (the session API cannot classify read-only versus
  write-capable MCP tools). Because the broad `read` allow would otherwise
  override the base policy's `*.env` and `*.env.*` ask rules, later `read`
  rules deny both sensitive env patterns and keep `*.env.example` allowed;
  those env denies still apply to reads outside the workspace.
  When no session exposes a workspace directory, session creation fails with
  `WorkspaceUnavailable` instead of falling back to OpenCode's default
  workspace.
  Session ids from this route start with `ses_`. Immediately after
  creation Hex reads `GET /api/session/{id}`, whose `data` carries the session
  (`agent` string and the ordered `permissions` array of
  `{action, resource, effect}` rules; `permissions` is omitted when none are
  set), and verifies `agent == "plan"` and that the returned permissions
  exactly match the ordered read-only ruleset before any prompt is queued. A
  missing/mismatched agent or ruleset, a non-200 or unparseable read-back
  surfaces "Hex couldn't confirm the research session is read-only, so it stopped. Say your phrase or press your shortcut again to retry.",
  leaves the session uncached, and runs no prompt.
  A cancelled or timed-out read-back keeps its own failure state. A later
  trigger creates a fresh session.
- `POST /api/session/{id}/prompt` accepts `{"text": ...}` and returns once the
  prompt is queued. A model/unsupported-model error body (`_tag` containing
  `Model`, or a `Model not found` / `Model unavailable` message) surfaces as
  the card's model failure. While the run is active Hex polls `GET
  /api/session/{id}` and `GET
  /api/session/{id}/message?order=desc&limit=8&type=assistant` every 250 ms
  within the overall request deadline, so progress and answer text stream to
  the card instead of waiting for the run to finish. That session response is
  `{"data": { ..., "time": { "created": ..., "updated": ..., "busy": ..., "idle": ... }, "outcome": "succeeded" | "failed" | "interrupted" }}`;
  `busy` and `idle` may be absent on a fresh session until its first prompt.
  On a fresh session `outcome` is absent while the run is active. On a reused
  session OpenCode keeps the previous run's outcome (stale `"succeeded"` or
  `"failed"`), advances `updated` and `busy`, and leaves `idle` at the
  previous run's timestamp (`idle < busy`) while the next prompt is active.
  Hex only treats a response as the just-queued prompt's completion when
  `outcome` is present; if either `busy` or `idle` is present, `idle` must be
  present and (when `busy` is present) `idle >= busy`; and — when the outcome
  matches the baseline outcome — `idle` has advanced past the baseline `idle`
  (the legacy `updated > baseline.updated` fallback applies only when both
  `busy` and `idle` are absent). A fresh session's first completion still
  finishes once `outcome` is present and the run is idle. Before prompting Hex
  snapshots the previous outcome, update time, idle time, and assistant
  message ids, so a reused session's stale outcome (including a stale
  `failed` outcome that must not surface `ModelFailed` while the new run is
  active) and earlier messages are ignored until the new completion.
- Assistant message reads yield newest-first messages (each with `id`,
  `time.created`, `content`, `finish`, optional `error`, and `model`) whose
  `content` parts are `text`, `reasoning`, or `tool`. Only messages newer than
  the pre-prompt baseline count. The newest new message whose `finish` is not
  `tool-calls` and that carries no error supplies the answer: its `text`
  parts grow while the model streams, and intermediate `tool-calls` messages,
  errored messages, reasoning parts, and all tool inputs/outputs are ignored.
  `tool` parts carry `name` and
  `state.status` (observed as `streaming`, then `pending`/`running`/
  `completed`/`error`); Hex maps only the tool name to friendly activity lines
  and never sends tool names, inputs, payloads, or logs to the card. A message
  with `error` or `finish: "error"` maps to a model failure, and an empty final
  answer maps to no answer. The final assistant message's `model`
  `Model.Ref` is reported as the answering model reference; Save records it
  with the question, answer, sources, timestamp, and research session id in the
  meeting manifest's additive `saved_research` list. Saved entries render under
  `## Research` in exported meeting Markdown and `hex meetings show --md` in
  trigger order, omitted when the list is empty, and never add a field to the
  JSON or MCP response contracts.
- The reply prompt asks for a `Question: <question>` first line and, when
  sources were used, a trailing `Sources:` list of `- <Service>: <Title> —
  <link>` lines. Hex parses that list into structured research sources
  (service, title, optional http(s) link); an unrecognized trailing section
  stays readable in the answer instead of being discarded. Links are never
  fetched or opened by Hex while rendering or parsing: clicking one calls the
  existing system browser-open path, and Copy produces plain text with the
  interpreted question, final answer, and sources.
- `POST /api/session/{id}/interrupt?resume=false` cancels a running request.
  Interrupts are best effort, bounded by a short transport deadline, and still
  attempt the loopback POST while the lab is off or Hex is quitting. A 404
  `SessionNotFoundError` clears the cached session so a later trigger creates a
  new one. A `failed` outcome maps to a model failure, `interrupted` to a
  cancelled request, and a timeout interrupts and forgets the session so the
  next trigger recreates it. Earlier `tool-calls` messages are never returned
  as the final answer.

Verified against the published OpenAPI reference and a running OpenCode
2.5.1 service (with the session completion and external-read contracts
re-verified on OpenCode 2.6.4): session creation with `agent`, `location`,
`permissions`, and `model` (`Model.Ref`, `{providerID, id}`) was retained and
returned by
`GET /api/session/{id}` (OpenCode also returned its resolved optional
`variant` on the `model` object); the temporary verification session was
deleted afterward. A live assistant message read exposed growing content with
`tool` parts in `state.status: "streaming"` while the run was active; a
completed `GET /api/session/{id}` returned `outcome: "succeeded"` with
`time.updated`; assistant message reads returned `model` as a `Model.Ref`
(`{providerID, id}` plus optional `variant`), required by the OpenAPI schema;
and interrupt requests answered as documented. The permission-evaluation
endpoint confirmed the ordered read rules on that service: `.env`, `foo.env`,
`.env.local`, `.env.production`, and `foo.env.test` resolve to `deny`, while
`.env.example` and `README.md` resolve to `allow`. On OpenCode 2.6.4, a
reused session's active second prompt returned the stale previous outcome
with `time.updated` and `time.busy` advanced while `time.idle` stayed at the
old timestamp (`idle < busy`), and actual completion returned `idle >= busy`
with a newer `idle`. A temporary 2.6.4 session verified that appending the
`external_directory` allow let `read` succeed outside the session workspace
while the session's `read` deny rules still rejected `.env` with
`Permission denied: read`.

## Updating The Baseline

Pin an exact CLI version and source commit for isolated release-validation runs,
then update this baseline after testing the contracts above, deadlines, and
cancellation. Resolve the exact published version rather than assuming a moving
dist-tag identifies a specific source commit.

Record the connected server's `/api/info` version. Do not replace a user's
running service to perform compatibility validation.

Keep regression coverage for registration privacy, stale registrations,
loopback-only admission, chunked answers, deadlines, and cancellation.
