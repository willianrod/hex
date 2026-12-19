//! OpenCode V2 research agent adapter.
//!
//! Contract verified against the OpenCode V2 HTTP API reference
//! (`https://opencode.ai/docs/build/api`, global OpenAPI document) and a running
//! OpenCode 2.5.1 service: `POST /api/session` creates a titled session with
//! `agent`, a `location` directory, and a per-session `permissions` ruleset
//! applied over the agent's rules; `POST /api/session/{id}/prompt` queues a
//! prompt; `POST /api/experimental/session/{id}/wait` waits for the run to
//! finish; `GET /api/session/{id}/message` reads assistant text parts; and
//! `POST /api/session/{id}/interrupt?resume=false` stops a run.
//!
//! Read-only enforcement is a default-deny session ruleset: every action is
//! denied first, then only read-only local workspace search and web reads are
//! allowed. Mutating tools (edits, shell, subagents, writes, sends, comments,
//! issue creation) stay denied and need no promise from the prompt, and all
//! MCP tools/resources stay denied in the first pass.

use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::{Agent, Deadline, Failure};
use crate::desktop::opencode_service::{self, Missing, Service};

const DISCOVERY_BUDGET: Duration = Duration::from_secs(3);
const SESSION_CREATE_BUDGET: Duration = Duration::from_secs(20);
const INTERRUPT_BUDGET: Duration = Duration::from_secs(2);
const POLL_INTERVAL: Duration = Duration::from_millis(250);

#[derive(Clone, Copy, Debug, Serialize)]
struct PermissionRule {
    action: &'static str,
    resource: &'static str,
    effect: &'static str,
}

/// Read-only default-deny ruleset for every research session. The first rule
/// denies everything, so no MCP tool, skill, subagent, shell, or edit can
/// run unless explicitly listed below.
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
}

#[derive(Serialize)]
struct Location<'a> {
    directory: &'a str,
}

#[derive(Serialize)]
struct CreateBody<'a> {
    title: &'a str,
    agent: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    location: Option<Location<'a>>,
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

#[derive(Deserialize)]
struct AssistantMessage {
    #[serde(default)]
    id: String,
    #[serde(default)]
    time: MessageTime,
    #[serde(default)]
    content: Vec<ContentPart>,
    #[serde(default)]
    finish: Option<String>,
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
    kind: String,
    #[serde(default)]
    text: Option<String>,
}

#[derive(Deserialize)]
struct SessionInfoResponse {
    data: SessionInfo,
}

#[derive(Deserialize)]
struct SessionInfo {
    #[serde(default)]
    outcome: Option<String>,
    #[serde(default)]
    time: WireTime,
}

struct SessionBaseline {
    outcome: Option<String>,
    updated: u64,
}

impl SessionBaseline {
    fn new(info: &SessionInfo) -> Self {
        Self {
            outcome: info.outcome.clone(),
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

#[derive(Clone, Copy)]
struct Call<'a> {
    deadline: Deadline,
    cancel: &'a AtomicBool,
    /// Normal requests stop when the lab turns off or Hex begins quitting.
    /// Best-effort interrupts keep only their transport deadline.
    gated: bool,
}

impl<'a> Call<'a> {
    fn new(deadline: Deadline, cancel: &'a AtomicBool) -> Self {
        Self {
            deadline,
            cancel,
            gated: true,
        }
    }

    /// A best-effort transport call whose only stop is its short deadline.
    fn transport(deadline: Deadline, cancel: &'a AtomicBool) -> Self {
        Self {
            deadline,
            cancel,
            gated: false,
        }
    }

    fn capped(self, budget: Duration) -> Self {
        Self {
            deadline: self.deadline.capped(budget),
            cancel: self.cancel,
            gated: self.gated,
        }
    }

    fn stopped(self) -> bool {
        self.cancel.load(Ordering::Acquire)
            || (self.gated && (!super::lab_enabled() || crate::desktop::process_exit::quitting()))
    }

    fn remaining(self) -> Result<Duration, Failure> {
        if self.stopped() {
            return Err(Failure::Cancelled);
        }
        let left = self.deadline.remaining();
        if left.is_zero() {
            Err(Failure::TimedOut)
        } else {
            Ok(left)
        }
    }

    fn request(
        self,
        service: &Service,
        method: &str,
        path: &str,
        body: Option<&[u8]>,
    ) -> Result<opencode_service::Response, Failure> {
        let left = self.remaining()?;
        match service.request(method, path, body, None, left, self.cancel) {
            Ok(response) => Ok(response),
            Err(_) if self.stopped() => Err(Failure::Cancelled),
            Err(error) => {
                let text = format!("{error:#}");
                if text.contains("exceeded") || text.contains("didn't answer") {
                    Err(Failure::TimedOut)
                } else {
                    Err(Failure::RequestFailed)
                }
            }
        }
    }
}

fn map_missing(missing: Missing) -> Failure {
    match missing {
        Missing::NotRunning => Failure::NotRunning,
        Missing::Outdated => Failure::Outdated,
    }
}

fn find_service(agent: &OpenCodeAgent, call: Call<'_>) -> Result<Service, Failure> {
    if call.stopped() {
        return Err(Failure::Cancelled);
    }
    let left = call.deadline.remaining();
    if left.is_zero() {
        return Err(Failure::TimedOut);
    }
    #[cfg(test)]
    if let Some(service) = agent.service.clone() {
        return Ok(service);
    }
    let _ = agent;
    match opencode_service::find_cancellable(left.min(DISCOVERY_BUDGET), call.cancel) {
        Ok(service) => Ok(service),
        Err(_) if call.stopped() => Err(Failure::Cancelled),
        Err(_) if call.deadline.expired() => Err(Failure::TimedOut),
        Err(missing) => Err(map_missing(missing)),
    }
}

fn body_has_tag(body: &[u8], tag: &str) -> bool {
    serde_json::from_slice::<Value>(body)
        .ok()
        .and_then(|value| value.get("_tag").and_then(Value::as_str).map(str::to_owned))
        .is_some_and(|value| value.contains(tag))
}

fn valid_session_id(id: &str) -> bool {
    id.starts_with("ses_")
        && id.len() > 4
        && id.len() <= 128
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'))
}

fn encode_body<T: Serialize>(value: &T) -> Result<Vec<u8>, Failure> {
    serde_json::to_vec(value).map_err(|_| Failure::RequestFailed)
}

fn resolve_workspace(service: &Service, call: Call<'_>) -> Result<Option<String>, Failure> {
    let response = call
        .request(service, "GET", "/api/session?order=desc&limit=50", None)
        .map_err(|failure| match failure {
            Failure::Cancelled | Failure::TimedOut => failure,
            _ => Failure::WorkspaceUnavailable,
        })?;
    if response.status != 200 {
        return Err(Failure::WorkspaceUnavailable);
    }
    let sessions: SessionsResponse =
        serde_json::from_slice(&response.body).map_err(|_| Failure::WorkspaceUnavailable)?;
    Ok(sessions
        .data
        .iter()
        .enumerate()
        .filter_map(|(index, session)| {
            session.directory().map(|directory| {
                (
                    session.time.viewed.unwrap_or(0),
                    session.time.updated,
                    std::cmp::Reverse(index),
                    directory,
                )
            })
        })
        .max_by_key(|(viewed, updated, index, _)| (*viewed, *updated, *index))
        .map(|(_, _, _, directory)| directory.to_owned()))
}

fn create_session(
    agent: &OpenCodeAgent,
    title: &str,
    deadline: Deadline,
    cancel: &AtomicBool,
) -> Result<String, Failure> {
    let call = Call::new(deadline, cancel);
    call.remaining()?;
    let service = find_service(agent, call)?;
    let create = call.capped(SESSION_CREATE_BUDGET);
    let workspace = resolve_workspace(&service, create)?;
    let body = CreateBody {
        title,
        agent: "plan",
        location: workspace.as_deref().map(|directory| Location { directory }),
        permissions: READ_ONLY_PERMISSIONS,
    };
    let body = encode_body(&body).map_err(|_| Failure::SessionFailed)?;
    let response = create
        .request(&service, "POST", "/api/session", Some(&body))
        .map_err(|failure| match failure {
            Failure::Cancelled | Failure::TimedOut => failure,
            _ => Failure::SessionFailed,
        })?;
    if response.status == 404 && body_has_tag(&response.body, "LocationNotFound") {
        return Err(Failure::WorkspaceUnavailable);
    }
    if !(200..300).contains(&response.status) {
        return Err(Failure::SessionFailed);
    }
    let created: CreateResponse =
        serde_json::from_slice(&response.body).map_err(|_| Failure::SessionFailed)?;
    valid_session_id(&created.data.id)
        .then_some(created.data.id)
        .ok_or(Failure::SessionFailed)
}

fn fetch_session_info(
    service: &Service,
    session: &str,
    call: Call<'_>,
) -> Result<SessionInfo, Failure> {
    let path = format!("/api/session/{session}");
    let response = call.request(service, "GET", &path, None)?;
    if response.status == 404 {
        return Err(Failure::SessionLost);
    }
    if !(200..300).contains(&response.status) {
        return Err(Failure::RequestFailed);
    }
    Ok(
        serde_json::from_slice::<SessionInfoResponse>(&response.body)
            .map_err(|_| Failure::RequestFailed)?
            .data,
    )
}

fn fetch_assistant_messages(
    service: &Service,
    session: &str,
    call: Call<'_>,
) -> Result<AssistantMessages, Failure> {
    let path = format!("/api/session/{session}/message?order=desc&limit=8&type=assistant");
    let response = call.request(service, "GET", &path, None)?;
    if response.status == 404 {
        return Err(Failure::SessionLost);
    }
    if !(200..300).contains(&response.status) {
        return Err(Failure::RequestFailed);
    }
    serde_json::from_slice(&response.body).map_err(|_| Failure::RequestFailed)
}

fn fetch_baseline(service: &Service, session: &str, call: Call<'_>) -> Result<Baseline, Failure> {
    let session_info = fetch_session_info(service, session, call)?;
    let messages = fetch_assistant_messages(service, session, call)?;
    Ok(Baseline::new(session_info, &messages))
}

fn completed_outcome(info: &SessionInfo) -> Result<(), Failure> {
    match info.outcome.as_deref() {
        Some("failed") => Err(Failure::ModelFailed),
        Some("interrupted") => Err(Failure::Cancelled),
        Some("succeeded") | None => Ok(()),
        Some(_) => Err(Failure::RequestFailed),
    }
}

fn wait_for_session(
    service: &Service,
    session: &str,
    call: Call<'_>,
    baseline: &Baseline,
) -> Result<(), Failure> {
    let path = format!("/api/experimental/session/{session}/wait");
    let response = call.request(service, "POST", &path, None)?;
    match response.status {
        200 | 204 => {
            let info = fetch_session_info(service, session, call)?;
            return completed_outcome(&info);
        }
        404 if body_has_tag(&response.body, "SessionNotFound") => {
            return Err(Failure::SessionLost);
        }
        404 | 503 => {}
        _ => return Err(Failure::RequestFailed),
    }
    loop {
        let info = fetch_session_info(service, session, call)?;
        if baseline.session.is_new_completion(&info) {
            return completed_outcome(&info);
        }
        let left = call.remaining()?;
        std::thread::sleep(left.min(POLL_INTERVAL));
        if call.stopped() {
            return Err(Failure::Cancelled);
        }
    }
}

fn extract_answer(messages: &AssistantMessages, baseline: &Baseline) -> Result<String, Failure> {
    let new_messages: Vec<&AssistantMessage> = messages
        .data
        .iter()
        .filter(|message| baseline.is_new(message))
        .collect();
    for message in &new_messages {
        if message.error.is_some() || message.finish.as_deref() == Some("error") {
            return Err(Failure::ModelFailed);
        }
    }
    let final_message = new_messages
        .into_iter()
        .filter(|message| message.finish.as_deref() != Some("tool-calls"))
        .max_by_key(|message| message.time.created);
    let Some(message) = final_message else {
        return Err(Failure::EmptyAnswer);
    };
    let text = message
        .content
        .iter()
        .filter(|part| part.kind == "text")
        .filter_map(|part| part.text.as_deref())
        .filter(|text| !text.trim().is_empty())
        .collect::<Vec<_>>()
        .join("\n");
    if text.trim().is_empty() {
        Err(Failure::EmptyAnswer)
    } else {
        Ok(text)
    }
}

impl Agent for OpenCodeAgent {
    fn create_session(
        &self,
        title: &str,
        deadline: Deadline,
        cancel: &AtomicBool,
    ) -> Result<String, Failure> {
        create_session(self, title, deadline, cancel)
    }

    fn ask(
        &self,
        session: &str,
        prompt: &str,
        deadline: Deadline,
        cancel: &AtomicBool,
    ) -> Result<String, Failure> {
        if !valid_session_id(session) {
            return Err(Failure::SessionLost);
        }
        let call = Call::new(deadline, cancel);
        call.remaining()?;
        let service = find_service(self, call)?;
        let baseline = fetch_baseline(&service, session, call)?;
        let body = encode_body(&json!({ "text": prompt }))?;
        let path = format!("/api/session/{session}/prompt");
        let response = call.request(&service, "POST", &path, Some(&body))?;
        if response.status == 404 {
            return Err(Failure::SessionLost);
        }
        if !(200..300).contains(&response.status) {
            return Err(Failure::RequestFailed);
        }
        wait_for_session(&service, session, call, &baseline)?;
        let messages = fetch_assistant_messages(&service, session, call)?;
        extract_answer(&messages, &baseline)
    }

    fn interrupt(&self, session: &str) {
        if !valid_session_id(session) {
            return;
        }
        let cancel = AtomicBool::new(false);
        let deadline = Deadline::after(INTERRUPT_BUDGET);
        let discovery = Call::transport(deadline, &cancel);
        let Ok(service) = find_service(self, discovery) else {
            return;
        };
        let path = format!("/api/session/{session}/interrupt?resume=false");
        let call = Call::transport(deadline, &cancel);
        let _ = call.request(&service, "POST", &path, None);
    }
}

#[cfg(test)]
#[path = "opencode_tests.rs"]
mod tests;
