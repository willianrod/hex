//! OpenCode V2 research agent adapter.
//!
//! Contract verified against the OpenCode V2 HTTP API reference
//! (`https://opencode.ai/docs/build/api`, global OpenAPI document) and a running
//! OpenCode 2.5.1 service: `POST /api/session` creates a titled session with
//! `agent`, a `location` directory, and a per-session `permissions` ruleset
//! applied over the agent's rules; `POST /api/session/{id}/prompt` queues a
//! prompt; while the run is active `GET /api/session/{id}` reports its
//! completion outcome and `GET /api/session/{id}/message` exposes growing
//! assistant text and tool activity parts used for streaming; and
//! `POST /api/session/{id}/interrupt?resume=false` stops a run.
//!
//! Read-only enforcement is a default-deny session ruleset: every action is
//! denied first, then only read-only local workspace search and web reads are
//! allowed. Mutating tools (edits, shell, subagents, writes, sends, comments,
//! issue creation) stay denied and need no promise from the prompt, and all
//! MCP tools/resources stay denied in the first pass. After creating a
//! session, Hex reads it back from `GET /api/session/{id}` and refuses to
//! prompt unless the `plan` agent and the complete read-only ruleset were
//! retained.

use std::collections::HashSet;
use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::{Agent, AgentUpdate, Answer, Failure, ModelRef, Progress, RequestContext, SessionId};
use crate::desktop::opencode_service::{self, Missing, Service};

const DISCOVERY_BUDGET: Duration = Duration::from_secs(3);
const SESSION_CREATE_BUDGET: Duration = Duration::from_secs(20);
const INTERRUPT_BUDGET: Duration = Duration::from_secs(2);
const POLL_INTERVAL: Duration = Duration::from_millis(250);
/// The OpenCode agent whose tool access stays limited to the session rules.
const READ_ONLY_AGENT: &str = "plan";

#[derive(Clone, Copy, Debug, Serialize)]
struct PermissionRule {
    action: &'static str,
    resource: &'static str,
    effect: &'static str,
}

/// Read-only default-deny ruleset for every research session. The first rule
/// denies everything, so no MCP tool, skill, subagent, shell, or edit can
/// run unless explicitly listed below. Sensitive env files inherit the base
/// policy's protection without letting the broad read allow override it.
const READ_ONLY_PERMISSIONS: &[PermissionRule] = &[
    PermissionRule {
        action: "*",
        resource: "*",
        effect: "deny",
    },
    PermissionRule {
        action: "read",
        resource: "*",
        effect: "allow",
    },
    // Inherit the base policy's sensitive-file protection: the broad read
    // allow above is later in the session ruleset and would otherwise
    // override the base `*.env` / `*.env.*` ask rules. Deny instead of ask
    // because no one answers an interactive prompt during a meeting request.
    PermissionRule {
        action: "read",
        resource: "*.env",
        effect: "deny",
    },
    PermissionRule {
        action: "read",
        resource: "*.env.*",
        effect: "deny",
    },
    PermissionRule {
        action: "read",
        resource: "*.env.example",
        effect: "allow",
    },
    PermissionRule {
        action: "glob",
        resource: "*",
        effect: "allow",
    },
    PermissionRule {
        action: "grep",
        resource: "*",
        effect: "allow",
    },
    PermissionRule {
        action: "webfetch",
        resource: "*",
        effect: "allow",
    },
    PermissionRule {
        action: "websearch",
        resource: "*",
        effect: "allow",
    },
];

#[derive(Clone, Debug, Default)]
pub struct OpenCodeAgent {
    #[cfg(test)]
    service: Option<Service>,
    #[cfg(test)]
    research: Option<ResearchConfig>,
}

#[derive(Clone, Debug, Default)]
struct ResearchConfig {
    workspace: Option<std::path::PathBuf>,
    model: Option<String>,
}

impl OpenCodeAgent {
    pub fn new() -> Self {
        Self::default()
    }

    #[cfg(test)]
    fn with_service(mut self, service: Service) -> Self {
        self.service = Some(service);
        self
    }

    #[cfg(test)]
    fn with_research_settings(
        mut self,
        workspace: Option<std::path::PathBuf>,
        model: Option<&str>,
    ) -> Self {
        self.research = Some(ResearchConfig {
            workspace,
            model: model.map(str::to_owned),
        });
        self
    }

    fn research_config(&self) -> ResearchConfig {
        #[cfg(test)]
        if let Some(research) = &self.research {
            return research.clone();
        }
        ResearchConfig {
            workspace: crate::app_settings::meeting_research_workspace(),
            model: crate::app_settings::meeting_research_model(),
        }
    }
}

#[derive(Serialize)]
struct Location<'a> {
    directory: &'a str,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
struct WireModelRef {
    id: String,
    #[serde(rename = "providerID")]
    provider_id: String,
}

impl WireModelRef {
    fn model_ref(&self) -> ModelRef {
        ModelRef {
            provider: self.provider_id.clone(),
            id: self.id.clone(),
        }
    }
}

#[derive(Serialize)]
struct CreateBody<'a> {
    title: &'a str,
    agent: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    model: Option<&'a WireModelRef>,
    location: Location<'a>,
    permissions: &'static [PermissionRule],
}

#[derive(Deserialize)]
struct CreateResponse {
    data: SessionCreated,
}

#[derive(Deserialize)]
struct SessionCreated {
    id: String,
}

#[derive(Deserialize)]
struct SessionsResponse {
    data: Vec<WireSession>,
}

#[derive(Deserialize)]
struct WireSession {
    #[serde(default)]
    time: WireTime,
    #[serde(default)]
    location: Option<WireLocation>,
    #[serde(default)]
    directory: Option<String>,
}

#[derive(Default, Deserialize)]
struct WireTime {
    #[serde(default)]
    updated: u64,
    #[serde(default)]
    viewed: Option<u64>,
}

#[derive(Default, Deserialize)]
struct WireLocation {
    #[serde(default)]
    directory: Option<String>,
}

fn configured_workspace(path: &Path) -> Result<String, Failure> {
    if !path.is_absolute() || !path.is_dir() || std::fs::read_dir(path).is_err() {
        return Err(Failure::WorkspaceUnavailable);
    }
    Ok(path.to_string_lossy().into_owned())
}

impl WireSession {
    fn directory(&self) -> Option<&str> {
        self.location
            .as_ref()
            .and_then(|location| location.directory.as_deref())
            .or(self.directory.as_deref())
            .filter(|directory| !directory.trim().is_empty())
    }
}

#[derive(Deserialize)]
struct AssistantMessages {
    data: Vec<AssistantMessage>,
}

macro_rules! wire_enum {
    ($name:ident { $($variant:ident => $wire:literal),+ $(,)? } unknown => $other:ident) => {
        #[derive(Clone, Copy, Debug, Eq, PartialEq)]
        enum $name {
            $($variant),+,
            $other,
        }

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D: serde::Deserializer<'de>>(
                deserializer: D,
            ) -> Result<Self, D::Error> {
                let value = String::deserialize(deserializer)?;
                Ok(match value.as_str() {
                    $($wire => Self::$variant),+,
                    _ => Self::$other,
                })
            }
        }
    };
}

wire_enum! {
    SessionOutcome {
        Succeeded => "succeeded",
        Failed => "failed",
        Interrupted => "interrupted",
    } unknown => Other
}

wire_enum! {
    MessageFinish {
        Error => "error",
        ToolCalls => "tool-calls",
    } unknown => Other
}

wire_enum! {
    ContentKind {
        Text => "text",
        Tool => "tool",
    } unknown => Other
}

#[derive(Deserialize)]
struct AssistantMessage {
    #[serde(default)]
    id: String,
    #[serde(default)]
    time: MessageTime,
    #[serde(default)]
    model: Option<WireModelRef>,
    #[serde(default)]
    content: Vec<ContentPart>,
    #[serde(default)]
    finish: Option<MessageFinish>,
    #[serde(default)]
    error: Option<Value>,
}

#[derive(Default, Deserialize)]
struct MessageTime {
    #[serde(default)]
    created: u64,
}

#[derive(Deserialize)]
struct ContentPart {
    #[serde(rename = "type")]
    kind: ContentKind,
    #[serde(default)]
    text: Option<String>,
    #[serde(default)]
    name: Option<String>,
}

#[derive(Deserialize)]
struct SessionInfoResponse {
    data: SessionInfo,
}

#[derive(Deserialize)]
struct WirePermissionRule {
    action: String,
    resource: String,
    effect: String,
}

#[derive(Deserialize)]
struct SessionInfo {
    #[serde(default)]
    outcome: Option<SessionOutcome>,
    #[serde(default)]
    time: WireTime,
    #[serde(default)]
    agent: Option<String>,
    #[serde(default)]
    permissions: Option<Vec<WirePermissionRule>>,
}

struct SessionBaseline {
    outcome: Option<SessionOutcome>,
    updated: u64,
}

impl SessionBaseline {
    fn new(info: &SessionInfo) -> Self {
        Self {
            outcome: info.outcome,
            updated: info.time.updated,
        }
    }

    fn is_new_completion(&self, info: &SessionInfo) -> bool {
        info.outcome.is_some()
            && (self.outcome.is_none()
                || info.outcome != self.outcome
                || info.time.updated > self.updated)
    }
}

struct Baseline {
    session: SessionBaseline,
    message_ids: HashSet<String>,
    newest_created: Option<u64>,
}

impl Baseline {
    fn new(session: SessionInfo, messages: &AssistantMessages) -> Self {
        let mut message_ids = HashSet::new();
        let mut newest_created = None;
        for message in &messages.data {
            if !message.id.is_empty() {
                message_ids.insert(message.id.clone());
            }
            newest_created = Some(newest_created.map_or(message.time.created, |newest: u64| {
                newest.max(message.time.created)
            }));
        }
        Self {
            session: SessionBaseline::new(&session),
            message_ids,
            newest_created,
        }
    }

    fn is_new(&self, message: &AssistantMessage) -> bool {
        if !message.id.is_empty() {
            !self.message_ids.contains(&message.id)
        } else {
            message.time.created > self.newest_created.unwrap_or(0)
        }
    }
}

/// One request through the authenticated loopback service, classifying stop
/// and timeout causes without parsing error text.
fn send_request(
    service: &Service,
    method: &str,
    path: &str,
    body: Option<&[u8]>,
    call: RequestContext<'_>,
) -> Result<opencode_service::Response, Failure> {
    let left = call.remaining()?;
    match service.request(method, path, body, None, left, call.cancel()) {
        Ok(response) => Ok(response),
        Err(_) if call.stopped() => Err(Failure::Cancelled),
        Err(error)
            if error
                .downcast_ref::<opencode_service::RequestError>()
                .is_some_and(opencode_service::RequestError::is_timed_out) =>
        {
            Err(Failure::TimedOut)
        }
        Err(_) => Err(Failure::RequestFailed),
    }
}

fn map_missing(missing: Missing) -> Failure {
    match missing {
        Missing::NotRunning => Failure::NotRunning,
        Missing::Outdated => Failure::Outdated,
    }
}

/// Keeps cancellation and timeout distinct while mapping any other failure to
/// the stage that raised it.
fn remap_failure(failure: Failure, mapped: Failure) -> Failure {
    match failure {
        Failure::Cancelled | Failure::TimedOut => failure,
        _ => mapped,
    }
}

fn find_service(call: RequestContext<'_>) -> Result<Service, Failure> {
    if call.stopped() {
        return Err(Failure::Cancelled);
    }
    let left = call.deadline().remaining();
    if left.is_zero() {
        return Err(Failure::TimedOut);
    }
    match opencode_service::find_cancellable(left.min(DISCOVERY_BUDGET), call.cancel()) {
        Ok(service) => Ok(service),
        Err(_) if call.stopped() => Err(Failure::Cancelled),
        Err(_) if call.deadline().expired() => Err(Failure::TimedOut),
        Err(missing) => Err(map_missing(missing)),
    }
}

fn error_body(body: &[u8]) -> Option<Value> {
    serde_json::from_slice::<Value>(body).ok()
}

fn value_has_tag(value: &Value, tag: &str) -> bool {
    value
        .get("_tag")
        .and_then(Value::as_str)
        .is_some_and(|value| value.contains(tag))
}

fn body_has_tag(body: &[u8], tag: &str) -> bool {
    error_body(body).is_some_and(|value| value_has_tag(&value, tag))
}

fn body_is_model_error(body: &[u8]) -> bool {
    let Some(value) = error_body(body) else {
        return false;
    };
    value_has_tag(&value, "Model")
        || value
            .get("message")
            .and_then(Value::as_str)
            .is_some_and(|message| {
                message.starts_with("Model unavailable") || message.starts_with("Model not found")
            })
}

fn encode_body<T: Serialize>(value: &T) -> Result<Vec<u8>, Failure> {
    serde_json::to_vec(value).map_err(|_| Failure::RequestFailed)
}

fn resolve_latest_workspace(
    service: &Service,
    call: RequestContext<'_>,
) -> Result<String, Failure> {
    let response = send_request(
        service,
        "GET",
        "/api/session?order=desc&limit=50",
        None,
        call,
    )
    .map_err(|failure| remap_failure(failure, Failure::WorkspaceUnavailable))?;
    if response.status != 200 {
        return Err(Failure::WorkspaceUnavailable);
    }
    let sessions: SessionsResponse =
        serde_json::from_slice(&response.body).map_err(|_| Failure::WorkspaceUnavailable)?;
    sessions
        .data
        .iter()
        .enumerate()
        .filter_map(|(index, session)| {
            session.directory().map(|directory| {
                let activity = session.time.viewed.unwrap_or(0).max(session.time.updated);
                (
                    activity,
                    session.time.updated,
                    std::cmp::Reverse(index),
                    directory,
                )
            })
        })
        .max_by_key(|(activity, updated, index, _)| (*activity, *updated, *index))
        .map(|(_, _, _, directory)| directory.to_owned())
        .ok_or(Failure::WorkspaceUnavailable)
}

fn create_session(
    agent: &OpenCodeAgent,
    title: &str,
    call: RequestContext<'_>,
) -> Result<SessionId, Failure> {
    call.remaining()?;
    let config = agent.research_config();
    let configured = config
        .workspace
        .as_deref()
        .map(configured_workspace)
        .transpose()?;
    let model = config
        .model
        .as_deref()
        .and_then(ModelRef::parse)
        .map(|model| WireModelRef {
            id: model.id,
            provider_id: model.provider,
        });
    let service = agent.service(call)?;
    let create = call.capped(SESSION_CREATE_BUDGET);
    let workspace = match configured {
        Some(workspace) => workspace,
        None => resolve_latest_workspace(&service, create)?,
    };
    let body = CreateBody {
        title,
        agent: READ_ONLY_AGENT,
        model: model.as_ref(),
        location: Location {
            directory: &workspace,
        },
        permissions: READ_ONLY_PERMISSIONS,
    };
    let body = encode_body(&body).map_err(|_| Failure::SessionFailed)?;
    let response = send_request(&service, "POST", "/api/session", Some(&body), create)
        .map_err(|failure| remap_failure(failure, Failure::SessionFailed))?;
    if response.status == 404 && body_has_tag(&response.body, "LocationNotFound") {
        return Err(Failure::WorkspaceUnavailable);
    }
    if body_is_model_error(&response.body) {
        return Err(Failure::ModelFailed);
    }
    if !(200..300).contains(&response.status) {
        return Err(Failure::SessionFailed);
    }
    let created: CreateResponse =
        serde_json::from_slice(&response.body).map_err(|_| Failure::SessionFailed)?;
    let session = SessionId::parse(created.data.id)?;
    verify_read_only(&service, &session, create)?;
    Ok(session)
}

fn permissions_retained(returned: Option<&[WirePermissionRule]>) -> bool {
    returned.is_some_and(|returned| {
        returned.len() == READ_ONLY_PERMISSIONS.len()
            && returned
                .iter()
                .zip(READ_ONLY_PERMISSIONS)
                .all(|(actual, expected)| {
                    actual.action == expected.action
                        && actual.resource == expected.resource
                        && actual.effect == expected.effect
                })
    })
}

/// Reads the created session back before any prompt is sent. A service that
/// drops the `plan` agent or changes the read-only rules must not run a
/// research request; the caller gets a clear failure and creates no prompt.
fn verify_read_only(
    service: &Service,
    session: &SessionId,
    call: RequestContext<'_>,
) -> Result<(), Failure> {
    let api = SessionApi::new(service, session, call);
    let response = api
        .get(&api.path(""))
        .map_err(|failure| remap_failure(failure, Failure::ReadOnlyUnverified))?;
    if response.status != 200 {
        return Err(Failure::ReadOnlyUnverified);
    }
    let created: SessionInfoResponse =
        serde_json::from_slice(&response.body).map_err(|_| Failure::ReadOnlyUnverified)?;
    let retained = created.data.agent.as_deref() == Some(READ_ONLY_AGENT)
        && permissions_retained(created.data.permissions.as_deref());
    if retained {
        Ok(())
    } else {
        Err(Failure::ReadOnlyUnverified)
    }
}

/// One OpenCode session endpoint bundle shared by the read and prompt
/// helpers.
#[derive(Clone, Copy)]
struct SessionApi<'a> {
    service: &'a Service,
    session: &'a SessionId,
    call: RequestContext<'a>,
}

impl<'a> SessionApi<'a> {
    const fn new(service: &'a Service, session: &'a SessionId, call: RequestContext<'a>) -> Self {
        Self {
            service,
            session,
            call,
        }
    }

    fn path(&self, suffix: &str) -> String {
        format!("/api/session/{}{suffix}", self.session)
    }

    fn get(&self, path: &str) -> Result<opencode_service::Response, Failure> {
        send_request(self.service, "GET", path, None, self.call)
    }

    /// Reads one JSON resource from a session, mapping missing sessions and
    /// failed or unparseable responses consistently.
    fn fetch_json<T: serde::de::DeserializeOwned>(&self, path: &str) -> Result<T, Failure> {
        let response = self.get(path)?;
        if response.status == 404 {
            return Err(Failure::SessionLost);
        }
        if !(200..300).contains(&response.status) {
            return Err(Failure::RequestFailed);
        }
        serde_json::from_slice(&response.body).map_err(|_| Failure::RequestFailed)
    }

    fn info(&self) -> Result<SessionInfo, Failure> {
        self.fetch_json::<SessionInfoResponse>(&self.path(""))
            .map(|response| response.data)
    }

    fn assistant_messages(&self) -> Result<AssistantMessages, Failure> {
        self.fetch_json(&self.path("/message?order=desc&limit=8&type=assistant"))
    }

    fn baseline(&self) -> Result<Baseline, Failure> {
        let session_info = self.info()?;
        let messages = self.assistant_messages()?;
        Ok(Baseline::new(session_info, &messages))
    }
}

fn completed_outcome(info: &SessionInfo) -> Result<(), Failure> {
    match info.outcome {
        Some(SessionOutcome::Failed) => Err(Failure::ModelFailed),
        Some(SessionOutcome::Interrupted) => Err(Failure::Cancelled),
        Some(SessionOutcome::Succeeded) | None => Ok(()),
        Some(SessionOutcome::Other) => Err(Failure::RequestFailed),
    }
}

fn message_text(message: &AssistantMessage) -> String {
    message
        .content
        .iter()
        .filter(|part| part.kind == ContentKind::Text)
        .filter_map(|part| part.text.as_deref())
        .filter(|text| !text.trim().is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

/// Maps an OpenCode tool name to a friendly progress activity. Unknown
/// tools fall back to a generic activity so no raw tool name reaches the UI.
fn progress_for_tool(name: &str) -> Progress {
    match name.trim().to_ascii_lowercase().as_str() {
        "read" | "read_file" | "list" | "ls" => Progress::ReadingWorkspace,
        "glob" | "grep" | "search" | "find" | "search_files" => Progress::SearchingWorkspace,
        "websearch" | "web_search" | "search_web" => Progress::SearchingWeb,
        "webfetch" | "web_fetch" | "fetch" | "read_url" => Progress::ReadingWeb,
        _ => Progress::Researching,
    }
}

fn new_messages<'a>(
    messages: &'a AssistantMessages,
    baseline: &Baseline,
) -> Vec<&'a AssistantMessage> {
    let mut new: Vec<&AssistantMessage> = messages
        .data
        .iter()
        .filter(|message| baseline.is_new(message))
        .collect();
    new.sort_by_key(|message| message.time.created);
    new
}

fn is_errored(message: &AssistantMessage) -> bool {
    message.error.is_some() || message.finish == Some(MessageFinish::Error)
}

/// The newest new assistant message that carries answer text, excluding
/// tool-call intermediates and errored messages.
fn final_message<'a>(messages: &[&'a AssistantMessage]) -> Option<&'a AssistantMessage> {
    messages
        .iter()
        .copied()
        .rev()
        .find(|message| message.finish != Some(MessageFinish::ToolCalls) && !is_errored(message))
}

/// Accumulates the newest assistant reply and activity across polled message
/// snapshots, emitting only changed updates. Text from intermediate
/// `tool-calls` messages and all reasoning/tool payloads stay out of the card.
#[derive(Default)]
struct StreamSnapshot {
    progress: Option<Progress>,
    raw: String,
}

impl StreamSnapshot {
    fn observe(
        &mut self,
        messages: &AssistantMessages,
        baseline: &Baseline,
        on_update: &mut dyn FnMut(AgentUpdate),
    ) {
        let new = new_messages(messages, baseline);
        let mut progress = None;
        for message in &new {
            for part in &message.content {
                if part.kind == ContentKind::Tool
                    && let Some(name) = part.name.as_deref()
                    && !name.trim().is_empty()
                {
                    progress = Some(progress_for_tool(name));
                }
            }
        }
        let answer = final_message(&new)
            .map(message_text)
            .filter(|raw| !raw.trim().is_empty());
        let next_progress = answer
            .as_ref()
            .map(|_| Progress::WritingAnswer)
            .or(progress);
        if let Some(next) = next_progress
            && self.progress != Some(next)
        {
            self.progress = Some(next);
            on_update(AgentUpdate::Progress(next));
        }
        if let Some(raw) = answer
            && raw != self.raw
        {
            self.raw = raw.clone();
            on_update(AgentUpdate::Answer(raw));
        }
    }
}

fn extract_answer(messages: &AssistantMessages, baseline: &Baseline) -> Result<Answer, Failure> {
    let new = new_messages(messages, baseline);
    if new.iter().any(|message| is_errored(message)) {
        return Err(Failure::ModelFailed);
    }
    let Some(message) = final_message(&new) else {
        return Err(Failure::EmptyAnswer);
    };
    let text = message_text(message);
    if text.trim().is_empty() {
        Err(Failure::EmptyAnswer)
    } else {
        Ok(Answer {
            text,
            model: message.model.as_ref().map(WireModelRef::model_ref),
        })
    }
}

fn ask_session(
    agent: &OpenCodeAgent,
    session: &SessionId,
    prompt: &str,
    request: RequestContext<'_>,
    on_update: &mut dyn FnMut(AgentUpdate),
) -> Result<Answer, Failure> {
    request.remaining()?;
    let service = agent.service(request)?;
    let gate = request.prompt_gate();
    request.remaining()?;
    let api = SessionApi::new(&service, session, request);
    let baseline = api.baseline()?;
    let body = encode_body(&json!({ "text": prompt }))?;
    let path = api.path("/prompt");
    let response = send_request(&service, "POST", &path, Some(&body), request)?;
    drop(gate);
    if !(200..300).contains(&response.status) {
        if body_is_model_error(&response.body) {
            return Err(Failure::ModelFailed);
        }
        return Err(if response.status == 404 {
            Failure::SessionLost
        } else {
            Failure::RequestFailed
        });
    }
    let mut snapshot = StreamSnapshot::default();
    loop {
        let info = api.info()?;
        if baseline.session.is_new_completion(&info) {
            completed_outcome(&info)?;
            let messages = api.assistant_messages()?;
            snapshot.observe(&messages, &baseline, on_update);
            return extract_answer(&messages, &baseline);
        }
        let messages = api.assistant_messages()?;
        snapshot.observe(&messages, &baseline, on_update);
        let left = request.remaining()?;
        std::thread::sleep(left.min(POLL_INTERVAL));
    }
}

impl OpenCodeAgent {
    fn service(&self, call: RequestContext<'_>) -> Result<Service, Failure> {
        #[cfg(test)]
        if let Some(service) = self.service.clone() {
            return Ok(service);
        }
        find_service(call)
    }
}

impl Agent for OpenCodeAgent {
    fn create_session(
        &self,
        title: &str,
        request: RequestContext<'_>,
    ) -> Result<SessionId, Failure> {
        create_session(self, title, request)
    }

    fn ask(
        &self,
        session: &SessionId,
        prompt: &str,
        request: RequestContext<'_>,
        on_update: &mut dyn FnMut(AgentUpdate),
    ) -> Result<Answer, Failure> {
        ask_session(self, session, prompt, request, on_update)
    }

    fn interrupt(&self, session: &SessionId) -> Result<(), Failure> {
        let cancel = AtomicBool::new(false);
        let deadline = super::Deadline::after(INTERRUPT_BUDGET);
        let discovery = RequestContext::transport(deadline, &cancel);
        let Ok(service) = self.service(discovery) else {
            return Ok(());
        };
        let path = format!("/api/session/{session}/interrupt?resume=false");
        let call = RequestContext::transport(deadline, &cancel);
        let Ok(response) = send_request(&service, "POST", &path, None, call) else {
            return Ok(());
        };
        if response.status == 404 && body_has_tag(&response.body, "SessionNotFound") {
            Err(Failure::SessionLost)
        } else {
            Ok(())
        }
    }
}

#[cfg(test)]
#[path = "opencode_test_support.rs"]
mod test_support;

#[cfg(test)]
#[path = "opencode_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "opencode_stream_tests.rs"]
mod stream_tests;
