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
//! denied first, then only read-only local search, web reads, and read-only
//! MCP resource access are allowed. Mutating tools (edits, shell, subagents,
//! writes, sends, comments, issue creation) stay denied and need no promise
//! from the prompt.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::{Agent, Failure};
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
    PermissionRule {
        action: "opencode_list_mcp_resources",
        resource: "*",
        effect: "allow",
    },
    PermissionRule {
        action: "opencode_read_mcp_resource",
        resource: "*",
        effect: "allow",
    },
    PermissionRule {
        action: "hex_*",
        resource: "*",
        effect: "allow",
    },
    PermissionRule {
        action: "hex-*",
        resource: "*",
        effect: "allow",
    },
];

#[derive(Clone, Debug, Default)]
pub struct OpenCodeAgent {
    workspace: Option<PathBuf>,
    #[cfg(test)]
    service: Option<Service>,
}

impl OpenCodeAgent {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_workspace(mut self, workspace: Option<PathBuf>) -> Self {
        self.workspace = workspace;
        self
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
    content: Vec<ContentPart>,
    #[serde(default)]
    finish: Option<String>,
    #[serde(default)]
    error: Option<Value>,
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
}

fn cancelled(cancel: &AtomicBool) -> bool {
    cancel.load(Ordering::Acquire)
        || !super::lab_enabled()
        || crate::desktop::process_exit::quitting()
}

fn find_service(agent: &OpenCodeAgent, cancel: &AtomicBool) -> Result<Service, Failure> {
    if cancelled(cancel) {
        return Err(Failure::Cancelled);
    }
    #[cfg(test)]
    if let Some(service) = agent.service.clone() {
        return Ok(service);
    }
    let _ = agent;
    match opencode_service::find_cancellable(DISCOVERY_BUDGET, cancel) {
        Ok(service) => Ok(service),
        Err(Missing::NotRunning) => Err(Failure::NotRunning),
        Err(Missing::Outdated) => Err(Failure::Outdated),
    }
}

fn remaining(
    started: Instant,
    timeout: Duration,
    cancel: &AtomicBool,
) -> Result<Duration, Failure> {
    if cancelled(cancel) {
        return Err(Failure::Cancelled);
    }
    let left = timeout.saturating_sub(started.elapsed());
    if left.is_zero() {
        Err(Failure::TimedOut)
    } else {
        Ok(left)
    }
}

fn request(
    service: &Service,
    method: &str,
    path: &str,
    body: Option<&[u8]>,
    timeout: Duration,
    started: Instant,
    cancel: &AtomicBool,
) -> Result<opencode_service::Response, Failure> {
    let left = remaining(started, timeout, cancel)?;
    match service.request(method, path, body, None, left, cancel) {
        Ok(response) => Ok(response),
        Err(error) if cancelled(cancel) => {
            let _ = error;
            Err(Failure::Cancelled)
        }
        Err(error) => {
            let text = format!("{error:#}");
            if text.contains("exceeded") || text.contains("didn't answer") {
                Err(Failure::TimedOut)
            } else {
                Err(Failure::SessionFailed)
            }
        }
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
    serde_json::to_vec(value).map_err(|_| Failure::SessionFailed)
}

fn resolve_workspace(
    service: &Service,
    started: Instant,
    timeout: Duration,
    cancel: &AtomicBool,
) -> Option<String> {
    let response = request(
        service,
        "GET",
        "/api/session?order=desc&limit=50",
        None,
        timeout,
        started,
        cancel,
    )
    .ok()?;
    if response.status != 200 {
        return None;
    }
    let sessions: SessionsResponse = serde_json::from_slice(&response.body).ok()?;
    sessions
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
        .map(|(_, _, _, directory)| directory.to_owned())
}

fn directory_of(path: &Path) -> Option<String> {
    path.is_dir().then(|| path.to_string_lossy().into_owned())
}

fn create_session(
    agent: &OpenCodeAgent,
    title: &str,
    workspace: Option<&Path>,
    cancel: &AtomicBool,
) -> Result<String, Failure> {
    let service = find_service(agent, cancel)?;
    let started = Instant::now();
    let timeout = SESSION_CREATE_BUDGET;
    let workspace = match workspace {
        Some(path) => Some(path.to_string_lossy().into_owned()),
        None => {
            if let Some(configured) = agent.workspace.as_deref() {
                if !configured.is_dir() {
                    return Err(Failure::WorkspaceUnavailable);
                }
                directory_of(configured)
            } else {
                resolve_workspace(&service, started, timeout, cancel)
            }
        }
    };
    let body = CreateBody {
        title,
        agent: "plan",
        location: workspace.as_deref().map(|directory| Location { directory }),
        permissions: READ_ONLY_PERMISSIONS,
    };
    let body = encode_body(&body)?;
    let response = request(
        &service,
        "POST",
        "/api/session",
        Some(&body),
        timeout,
        started,
        cancel,
    )?;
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

fn wait_for_session(
    service: &Service,
    session: &str,
    timeout: Duration,
    started: Instant,
    cancel: &AtomicBool,
) -> Result<(), Failure> {
    let path = format!("/api/experimental/session/{session}/wait");
    let response = request(service, "POST", &path, None, timeout, started, cancel)?;
    match response.status {
        200 | 204 => return Ok(()),
        404 if body_has_tag(&response.body, "SessionNotFound") => {
            return Err(Failure::SessionLost);
        }
        404 | 503 => {}
        _ => return Err(Failure::SessionFailed),
    }
    let info_path = format!("/api/session/{session}");
    loop {
        let response = request(service, "GET", &info_path, None, timeout, started, cancel)?;
        if response.status == 404 {
            return Err(Failure::SessionLost);
        }
        if !(200..300).contains(&response.status) {
            return Err(Failure::SessionFailed);
        }
        if let Ok(info) = serde_json::from_slice::<SessionInfoResponse>(&response.body)
            && info.data.outcome.is_some()
        {
            return Ok(());
        }
        let left = remaining(started, timeout, cancel)?;
        let wait = left.min(POLL_INTERVAL);
        std::thread::sleep(wait);
        if cancelled(cancel) {
            return Err(Failure::Cancelled);
        }
    }
}

fn extract_answer(body: &[u8]) -> Result<String, Failure> {
    let parsed: AssistantMessages =
        serde_json::from_slice(body).map_err(|_| Failure::SessionFailed)?;
    let mut fallback = None;
    for message in &parsed.data {
        if message.error.is_some() || message.finish.as_deref() == Some("error") {
            return Err(Failure::ModelFailed);
        }
        let text = message
            .content
            .iter()
            .filter(|part| part.kind == "text")
            .filter_map(|part| part.text.as_deref())
            .filter(|text| !text.trim().is_empty())
            .collect::<Vec<_>>()
            .join("\n");
        if text.trim().is_empty() {
            continue;
        }
        if message.finish.as_deref() == Some("tool-calls") {
            fallback.get_or_insert(text);
            continue;
        }
        return Ok(text);
    }
    fallback.ok_or(Failure::EmptyAnswer)
}

impl Agent for OpenCodeAgent {
    fn create_session(
        &self,
        title: &str,
        workspace: Option<&Path>,
        cancel: &AtomicBool,
    ) -> Result<String, Failure> {
        create_session(self, title, workspace, cancel)
    }

    fn ask(
        &self,
        session: &str,
        prompt: &str,
        timeout: Duration,
        cancel: &AtomicBool,
    ) -> Result<String, Failure> {
        if !valid_session_id(session) {
            return Err(Failure::SessionLost);
        }
        let service = find_service(self, cancel)?;
        let started = Instant::now();
        let body = encode_body(&json!({ "text": prompt }))?;
        let path = format!("/api/session/{session}/prompt");
        let response = request(
            &service,
            "POST",
            &path,
            Some(&body),
            timeout,
            started,
            cancel,
        )?;
        if response.status == 404 {
            return Err(Failure::SessionLost);
        }
        if !(200..300).contains(&response.status) {
            return Err(Failure::SessionFailed);
        }
        wait_for_session(&service, session, timeout, started, cancel)?;
        let path = format!("/api/session/{session}/message?order=desc&limit=8&type=assistant");
        let response = request(&service, "GET", &path, None, timeout, started, cancel)?;
        if response.status == 404 {
            return Err(Failure::SessionLost);
        }
        if !(200..300).contains(&response.status) {
            return Err(Failure::SessionFailed);
        }
        extract_answer(&response.body)
    }

    fn interrupt(&self, session: &str) {
        if !valid_session_id(session) {
            return;
        }
        let cancelled = AtomicBool::new(false);
        let Ok(service) = find_service(self, &cancelled) else {
            return;
        };
        let path = format!("/api/session/{session}/interrupt?resume=false");
        let _ = service.request("POST", &path, None, None, INTERRUPT_BUDGET, &cancelled);
    }
}

/// Serializes the prompt and deadline together for tests, without exposing
/// prompt text in any error.
#[cfg(test)]
fn prompt_body(prompt: &str) -> Result<Vec<u8>, Failure> {
    encode_body(&json!({ "text": prompt }))
}

#[cfg(test)]
#[path = "opencode_tests.rs"]
mod tests;
