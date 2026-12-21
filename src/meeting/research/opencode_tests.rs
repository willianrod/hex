use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

use serde_json::Value;

use super::*;
use crate::desktop::opencode_service::Missing;
use crate::desktop::opencode_service::tests::{fixture, register, serve, wsl_fixture};
use crate::meeting::research::{Agent, Deadline, LabGuard, RequestContext, SessionId};

use super::test_support::{EMPTY_MESSAGES, baseline_routes, completed_session, message, session};

trait TestAgent {
    fn create_for(
        &self,
        title: &str,
        deadline: Deadline,
        cancel: &AtomicBool,
    ) -> Result<SessionId, Failure>;
    fn ask_for(
        &self,
        session: &str,
        prompt: &str,
        deadline: Deadline,
        cancel: &AtomicBool,
    ) -> Result<Answer, Failure>;
}

impl TestAgent for OpenCodeAgent {
    fn create_for(
        &self,
        title: &str,
        deadline: Deadline,
        cancel: &AtomicBool,
    ) -> Result<SessionId, Failure> {
        let gate = std::sync::Mutex::new(());
        self.create_session(title, RequestContext::new(deadline, cancel, &gate))
    }

    fn ask_for(
        &self,
        session: &str,
        prompt: &str,
        deadline: Deadline,
        cancel: &AtomicBool,
    ) -> Result<Answer, Failure> {
        let gate = std::sync::Mutex::new(());
        let session = SessionId::parse(session).unwrap();
        self.ask(
            &session,
            prompt,
            RequestContext::new(deadline, cancel, &gate),
            &mut |_| {},
        )
    }
}

fn read_only_permissions() -> Value {
    Value::Array(
        READ_ONLY_PERMISSIONS
            .iter()
            .map(|rule| {
                serde_json::json!({
                    "action": rule.action,
                    "resource": rule.resource,
                    "effect": rule.effect,
                })
            })
            .collect(),
    )
}

fn verified_session(id: &str) -> (String, u16, String) {
    verified_session_response(id, Some("plan"), Some(read_only_permissions()))
}

fn verified_session_response(
    id: &str,
    agent: Option<&str>,
    permissions: Option<Value>,
) -> (String, u16, String) {
    let mut data = serde_json::Map::new();
    if let Some(agent) = agent {
        data.insert("agent".into(), Value::String(agent.into()));
    }
    if let Some(permissions) = permissions {
        data.insert("permissions".into(), permissions);
    }
    (
        format!("GET /api/session/{id}"),
        200,
        serde_json::json!({ "data": Value::Object(data) }).to_string(),
    )
}

struct StateHome {
    previous: Option<std::ffi::OsString>,
}

impl StateHome {
    fn set(root: &std::path::Path) -> Self {
        let previous = std::env::var_os("XDG_STATE_HOME");
        // SAFETY: nextest runs each test in its own process, and this guard
        // restores the variable before the test process exits.
        unsafe { std::env::set_var("XDG_STATE_HOME", root) };
        Self { previous }
    }
}

impl Drop for StateHome {
    fn drop(&mut self) {
        // SAFETY: this test process owns the variable while the guard lives.
        unsafe {
            match &self.previous {
                Some(previous) => std::env::set_var("XDG_STATE_HOME", previous),
                None => std::env::remove_var("XDG_STATE_HOME"),
            }
        }
    }
}

#[test]
fn create_session_uses_the_latest_workspace_plan_agent_and_read_only_rules() {
    let _lab = LabGuard::enable();
    let sessions = serde_json::json!({
        "data": [
            {
                "id": "ses_a",
                "time": {"updated": 100, "viewed": 200},
                "location": {"directory": "/p/a"}
            },
            {
                "id": "ses_b",
                "time": {"updated": 300},
                "location": {"directory": "/p/b"}
            }
        ],
        "cursor": {"previous": null, "next": null}
    })
    .to_string();
    let (url, server) = serve(vec![
        ("GET /api/session?order=desc&limit=50".into(), 200, sessions),
        (
            "POST /api/session".into(),
            200,
            r#"{"data":{"id":"ses_research"}}"#.into(),
        ),
        verified_session("ses_research"),
    ]);
    let agent = OpenCodeAgent::new().with_service(fixture(&url));
    let id = agent
        .create_for(
            "Hex research · Design sync",
            Deadline::after(Duration::from_secs(30)),
            &AtomicBool::new(false),
        )
        .unwrap();
    assert_eq!(id.as_str(), "ses_research");
    let received = server.join().unwrap();
    assert_eq!(received.len(), 3);
    assert!(
        received[2]
            .0
            .starts_with("GET /api/session/ses_research HTTP/1.1")
    );
    let body: Value = serde_json::from_slice(&received[1].1).unwrap();
    assert_eq!(body["title"], "Hex research · Design sync");
    assert_eq!(body["agent"], "plan");
    assert!(
        body.get("model").is_none(),
        "unset research model leaves OpenCode's default"
    );
    assert_eq!(
        body["location"]["directory"], "/p/b",
        "latest activity max(viewed, updated): b at 300 beats a at 200"
    );
    let rules = body["permissions"].as_array().unwrap();
    assert_eq!(rules.len(), READ_ONLY_PERMISSIONS.len());
    assert_eq!(rules[0]["action"], "*");
    assert_eq!(rules[0]["resource"], "*");
    assert_eq!(rules[0]["effect"], "deny");
    let read_allow = rules
        .iter()
        .position(|rule| {
            rule["action"] == "read" && rule["effect"] == "allow" && rule["resource"] == "*"
        })
        .expect("broad read allow");
    let env_deny = rules
        .iter()
        .position(|rule| {
            rule["action"] == "read" && rule["effect"] == "deny" && rule["resource"] == "*.env"
        })
        .expect("*.env deny");
    let env_dot_deny = rules
        .iter()
        .position(|rule| {
            rule["action"] == "read" && rule["effect"] == "deny" && rule["resource"] == "*.env.*"
        })
        .expect("*.env.* deny");
    let env_example_allow = rules
        .iter()
        .position(|rule| {
            rule["action"] == "read"
                && rule["effect"] == "allow"
                && rule["resource"] == "*.env.example"
        })
        .expect("*.env.example allow");
    assert!(read_allow < env_deny && env_deny < env_dot_deny);
    assert!(env_dot_deny < env_example_allow);
    assert!(rules.iter().all(|rule| {
        !(rule["action"] == "read" && rule["resource"] == "*.env" && rule["effect"] == "allow")
    }));
    let external_allows: Vec<_> = rules
        .iter()
        .filter(|rule| {
            rule["action"] == "external_directory"
                && rule["resource"] == "*"
                && rule["effect"] == "allow"
        })
        .collect();
    assert_eq!(
        external_allows.len(),
        1,
        "external_directory is allowed exactly once for *"
    );
    assert_eq!(
        rules
            .iter()
            .filter(|rule| rule["action"] == "external_directory")
            .count(),
        1,
        "no other external_directory rules"
    );
    let mut allowed: Vec<&str> = rules
        .iter()
        .filter(|rule| rule["effect"] == "allow")
        .filter_map(|rule| rule["action"].as_str())
        .collect();
    allowed.sort_unstable();
    allowed.dedup();
    assert_eq!(
        allowed,
        [
            "external_directory",
            "glob",
            "grep",
            "read",
            "webfetch",
            "websearch"
        ],
        "first-pass research allows local read/search (including external directories) and web reads only; no MCP tools or resources"
    );
    assert!(rules.iter().all(|rule| {
        rule["effect"] != "allow"
            || !matches!(
                rule["action"].as_str(),
                Some("edit" | "write" | "shell" | "subagent" | "question" | "skill")
            )
    }));
    assert_eq!(READ_ONLY_PERMISSIONS[0].resource, "*");
}

#[test]
fn create_session_refuses_when_read_only_enforcement_is_not_verified() {
    let _lab = LabGuard::enable();
    let deadline = Deadline::after(Duration::from_secs(30));
    let cancel = AtomicBool::new(false);
    let list = || {
        (
            "GET /api/session?order=desc&limit=50".into(),
            200,
            r#"{"data":[{"id":"ses_ws","time":{"updated":1},"location":{"directory":"/p/a"}}],"cursor":{"previous":null,"next":null}}"#.into(),
        )
    };
    let created = || {
        (
            "POST /api/session".into(),
            200,
            r#"{"data":{"id":"ses_research"}}"#.into(),
        )
    };
    let mut reordered = read_only_permissions();
    reordered.as_array_mut().unwrap().swap(1, 2);
    let mut missing_external = read_only_permissions();
    missing_external
        .as_array_mut()
        .unwrap()
        .retain(|rule| rule["action"] != "external_directory");
    let mut altered_external = read_only_permissions();
    altered_external
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|rule| rule["action"] == "external_directory")
        .unwrap()["resource"] = serde_json::json!("/");
    let mut extra_allow = read_only_permissions();
    extra_allow.as_array_mut().unwrap().push(serde_json::json!({
        "action": "edit",
        "resource": "*",
        "effect": "allow"
    }));
    let mut duplicate_external = read_only_permissions();
    duplicate_external
        .as_array_mut()
        .unwrap()
        .push(serde_json::json!({
            "action": "external_directory",
            "resource": "*",
            "effect": "allow"
        }));
    let cases = [
        (
            "agent mismatch",
            verified_session_response("ses_research", Some("build"), Some(read_only_permissions())),
        ),
        (
            "missing agent",
            verified_session_response("ses_research", None, Some(read_only_permissions())),
        ),
        (
            "missing permissions",
            verified_session_response("ses_research", Some("plan"), None),
        ),
        (
            "reordered permissions",
            verified_session_response("ses_research", Some("plan"), Some(reordered)),
        ),
        (
            "missing external_directory",
            verified_session_response("ses_research", Some("plan"), Some(missing_external)),
        ),
        (
            "altered external_directory",
            verified_session_response("ses_research", Some("plan"), Some(altered_external)),
        ),
        (
            "extra allow",
            verified_session_response("ses_research", Some("plan"), Some(extra_allow)),
        ),
        (
            "duplicate external_directory",
            verified_session_response("ses_research", Some("plan"), Some(duplicate_external)),
        ),
        (
            "read-back HTTP failure",
            ("GET /api/session/ses_research".into(), 500, "nope".into()),
        ),
        (
            "read-back parse failure",
            (
                "GET /api/session/ses_research".into(),
                200,
                "not json".into(),
            ),
        ),
    ];
    for (label, verification) in cases {
        let (url, server) = serve(vec![list(), created(), verification]);
        let agent = OpenCodeAgent::new().with_service(fixture(&url));
        assert_eq!(
            agent.create_for("Hex research · Verify", deadline, &cancel),
            Err(Failure::ReadOnlyUnverified),
            "{label}"
        );
        assert_eq!(
            server.join().unwrap().len(),
            3,
            "{label}: an unverified session is reported before any prompt"
        );
    }
}

#[test]
fn workspace_lookup_and_location_failures_surface_workspace_unavailable() {
    let _lab = LabGuard::enable();
    let deadline = Deadline::after(Duration::from_secs(30));
    let cancel = AtomicBool::new(false);

    let (url, server) = serve(vec![(
        "GET /api/session?order=desc&limit=50".into(),
        200,
        r#"{"data":[],"cursor":{"previous":null,"next":null}}"#.into(),
    )]);
    let agent = OpenCodeAgent::new().with_service(fixture(&url));
    assert_eq!(
        agent.create_for("Hex research · Empty", deadline, &cancel),
        Err(Failure::WorkspaceUnavailable)
    );
    assert_eq!(server.join().unwrap().len(), 1);

    let (url, server) = serve(vec![(
        "GET /api/session?order=desc&limit=50".into(),
        200,
        r#"{"data":[{"id":"ses_no_dir","time":{"updated":500},"location":{}}],"cursor":{"previous":null,"next":null}}"#.into(),
    )]);
    let agent = OpenCodeAgent::new().with_service(fixture(&url));
    assert_eq!(
        agent.create_for("Hex research · Missing directory", deadline, &cancel),
        Err(Failure::WorkspaceUnavailable)
    );
    assert_eq!(server.join().unwrap().len(), 1);

    // Non-200 session lookup fails instead of creating an unscoped session.
    let (url, server) = serve(vec![(
        "GET /api/session?order=desc&limit=50".into(),
        500,
        "nope".into(),
    )]);
    let agent = OpenCodeAgent::new().with_service(fixture(&url));
    assert_eq!(
        agent.create_for("Hex research · Bad status", deadline, &cancel),
        Err(Failure::WorkspaceUnavailable)
    );
    assert_eq!(server.join().unwrap().len(), 1);

    // Unparseable session list fails too.
    let (url, server) = serve(vec![(
        "GET /api/session?order=desc&limit=50".into(),
        200,
        "not json".into(),
    )]);
    let agent = OpenCodeAgent::new().with_service(fixture(&url));
    assert_eq!(
        agent.create_for("Hex research · Bad parse", deadline, &cancel),
        Err(Failure::WorkspaceUnavailable)
    );
    assert_eq!(server.join().unwrap().len(), 1);

    // A transport failure on the workspace lookup maps to the same class.
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/", listener.local_addr().unwrap());
    let server = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut request = [0u8; 256];
        let _ = std::io::Read::read(&mut stream, &mut request);
    });
    let agent = OpenCodeAgent::new().with_service(fixture(&url));
    assert_eq!(
        agent.create_for("Hex research · Gone", deadline, &cancel),
        Err(Failure::WorkspaceUnavailable)
    );
    server.join().unwrap();

    let (url, server) = serve(vec![
        (
            "GET /api/session?order=desc&limit=50".into(),
            200,
            r#"{"data":[{"id":"ses_a","time":{"updated":100},"location":{"directory":"/p/a"}}],"cursor":{"previous":null,"next":null}}"#.into(),
        ),
        (
            "POST /api/session".into(),
            404,
            r#"{"_tag":"LocationNotFoundError","message":"missing"}"#.into(),
        ),
    ]);
    let agent = OpenCodeAgent::new().with_service(fixture(&url));
    assert_eq!(
        agent.create_for("Hex research · Location", deadline, &cancel),
        Err(Failure::WorkspaceUnavailable)
    );
    assert_eq!(server.join().unwrap().len(), 2);
}

struct TempWorkspace(std::path::PathBuf);

impl TempWorkspace {
    fn new(label: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "hex-research-workspace-{label}-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }
}

impl Drop for TempWorkspace {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn create_session_uses_the_pinned_workspace_and_configured_model() {
    let _lab = LabGuard::enable();
    let workspace = TempWorkspace::new("pinned");
    let deadline = Deadline::after(Duration::from_secs(30));
    let cancel = AtomicBool::new(false);
    let (url, server) = serve(vec![
        (
            "POST /api/session".into(),
            200,
            r#"{"data":{"id":"ses_research"}}"#.into(),
        ),
        verified_session("ses_research"),
    ]);
    let agent = OpenCodeAgent::new()
        .with_service(fixture(&url))
        .with_research_settings(Some(workspace.0.clone()), Some("openai/gpt-5.4-mini"));
    let id = agent
        .create_for("Hex research · Pinned", deadline, &cancel)
        .unwrap();
    assert_eq!(id.as_str(), "ses_research");
    let received = server.join().unwrap();
    assert_eq!(
        received.len(),
        2,
        "a pinned workspace skips the active-workspace session lookup"
    );
    let body: Value = serde_json::from_slice(&received[0].1).unwrap();
    assert_eq!(
        body["location"]["directory"],
        workspace.0.to_string_lossy().as_ref()
    );
    assert_eq!(
        body["model"],
        serde_json::json!({"providerID": "openai", "id": "gpt-5.4-mini"})
    );
    assert!(
        received[1]
            .0
            .starts_with("GET /api/session/ses_research HTTP/1.1")
    );
}

#[test]
fn wsl_workspace_overrides_map_to_the_distribution_and_native_paths_stay_windows() {
    let wsl = wsl_fixture("http://127.0.0.1:1/", std::env::temp_dir(), "/home/user");
    assert!(wsl.is_wsl());
    assert_eq!(
        workspace_for_service(&wsl, Path::new(r"C:\Users\user\repo")),
        Ok("/mnt/c/Users/user/repo".into())
    );
    assert_eq!(
        workspace_for_service(&wsl, Path::new(r"\\?\D:\code\hex")),
        Ok("/mnt/d/code/hex".into())
    );
    assert_eq!(
        workspace_for_service(&wsl, Path::new(r"\\server\share\repo")),
        Err(Failure::WorkspaceUnavailable),
        "a WSL distribution without that share fails instead of sending a Windows path"
    );
    let native = fixture("http://127.0.0.1:1/");
    assert!(!native.is_wsl());
    assert_eq!(
        workspace_for_service(&native, Path::new(r"C:\Users\user\repo")),
        Ok(r"C:\Users\user\repo".into())
    );
    assert_eq!(
        workspace_for_service(&native, Path::new(r"\\?\C:\Users\user\repo")),
        Ok(r"C:\Users\user\repo".into()),
        "the verbatim prefix canonicalize adds is stripped for a native Windows service"
    );
}

#[test]
fn active_workspace_resolution_uses_the_server_path_for_a_wsl_service() {
    let _lab = LabGuard::enable();
    let sessions = serde_json::json!({
        "data": [
            {
                "id": "ses_wsl",
                "time": {"updated": 700},
                "location": {"directory": "/home/user/repos/hex"}
            }
        ],
        "cursor": {"previous": null, "next": null}
    })
    .to_string();
    let (url, server) = serve(vec![
        ("GET /api/session?order=desc&limit=50".into(), 200, sessions),
        (
            "POST /api/session".into(),
            200,
            r#"{"data":{"id":"ses_research"}}"#.into(),
        ),
        verified_session("ses_research"),
    ]);
    let agent = OpenCodeAgent::new()
        .with_service(wsl_fixture(&url, std::env::temp_dir(), "/home/user"))
        .with_research_settings(None, None);
    let id = agent
        .create_for(
            "Hex research · WSL workspace",
            Deadline::after(Duration::from_secs(30)),
            &AtomicBool::new(false),
        )
        .unwrap();
    assert_eq!(id.as_str(), "ses_research");
    let received = server.join().unwrap();
    assert_eq!(received.len(), 3);
    let body: Value = serde_json::from_slice(&received[1].1).unwrap();
    assert_eq!(
        body["location"]["directory"], "/home/user/repos/hex",
        "the active OpenCode session already names a server-side workspace"
    );
    assert!(
        received[1].0.starts_with("POST /api/session HTTP/1.1"),
        "{:?}",
        received[1].0
    );
}

#[cfg(target_os = "windows")]
#[test]
fn pinned_windows_workspace_is_sent_as_a_wsl_linux_path() {
    let _lab = LabGuard::enable();
    let workspace = TempWorkspace::new("wsl-pinned");
    let service = wsl_fixture("http://127.0.0.1:1/", std::env::temp_dir(), "/home/user");
    let expected = service.wsl_directory(&workspace.0).unwrap();
    let (url, server) = serve(vec![
        (
            "POST /api/session".into(),
            200,
            r#"{"data":{"id":"ses_research"}}"#.into(),
        ),
        verified_session("ses_research"),
    ]);
    let service = wsl_fixture(&url, std::env::temp_dir(), "/home/user");
    let agent = OpenCodeAgent::new()
        .with_service(service)
        .with_research_settings(Some(workspace.0.clone()), None);
    let id = agent
        .create_for(
            "Hex research · Pinned WSL",
            Deadline::after(Duration::from_secs(30)),
            &AtomicBool::new(false),
        )
        .unwrap();
    assert_eq!(id.as_str(), "ses_research");
    let received = server.join().unwrap();
    assert_eq!(received.len(), 2);
    let body: Value = serde_json::from_slice(&received[0].1).unwrap();
    assert_eq!(body["location"]["directory"], expected.as_str());
    assert!(expected.starts_with("/mnt/"), "{expected:?}");
}

#[test]
fn invalid_or_empty_research_models_fall_back_to_opencodes_default() {
    let _lab = LabGuard::enable();
    let workspace = TempWorkspace::new("model-fallback");
    let deadline = Deadline::after(Duration::from_secs(30));
    let cancel = AtomicBool::new(false);
    for saved in ["", "   ", "gpt-5", "openai/", "   /model"] {
        let (url, server) = serve(vec![
            (
                "POST /api/session".into(),
                200,
                r#"{"data":{"id":"ses_research"}}"#.into(),
            ),
            verified_session("ses_research"),
        ]);
        let agent = OpenCodeAgent::new()
            .with_service(fixture(&url))
            .with_research_settings(Some(workspace.0.clone()), Some(saved));
        assert_eq!(
            agent
                .create_for("Hex research · Default", deadline, &cancel)
                .unwrap()
                .as_str(),
            "ses_research",
            "{saved:?}"
        );
        let body: Value = serde_json::from_slice(&server.join().unwrap()[0].1).unwrap();
        assert!(body.get("model").is_none(), "{saved:?}: {body}");
    }
}

#[test]
fn missing_or_unreadable_pinned_workspaces_fail_without_contacting_opencode() {
    let _lab = LabGuard::enable();
    let deadline = Deadline::after(Duration::from_secs(30));
    let cancel = AtomicBool::new(false);
    let missing_root = TempWorkspace::new("missing-parent");
    let missing = missing_root.0.join("gone");
    let file_root = TempWorkspace::new("file-parent");
    let file = file_root.0.join("plain.txt");
    std::fs::write(&file, "not a folder").unwrap();
    let relative = std::path::PathBuf::from("relative-research-workspace");
    for workspace in [missing, file, relative] {
        let (url, server) = serve(vec![]);
        let agent = OpenCodeAgent::new()
            .with_service(fixture(&url))
            .with_research_settings(Some(workspace), None);
        assert_eq!(
            agent.create_for("Hex research · Missing", deadline, &cancel),
            Err(Failure::WorkspaceUnavailable)
        );
        assert!(
            server.join().unwrap().is_empty(),
            "the unavailable workspace fails before any OpenCode request"
        );
    }
}

#[test]
fn unavailable_research_models_map_to_the_model_failure() {
    let _lab = LabGuard::enable();
    let workspace = TempWorkspace::new("model-error");
    let deadline = Deadline::after(Duration::from_secs(30));
    let cancel = AtomicBool::new(false);
    for error in [
        serde_json::json!({"_tag": "ModelNotFoundError", "message": "missing"}),
        serde_json::json!({"_tag": "UnsupportedModelError", "message": "missing"}),
        serde_json::json!({
            "_tag": "InvalidRequestError",
            "message": "Model not found: openai/gpt-5.4-mini"
        }),
    ] {
        let (url, server) = serve(vec![("POST /api/session".into(), 400, error.to_string())]);
        let agent = OpenCodeAgent::new()
            .with_service(fixture(&url))
            .with_research_settings(Some(workspace.0.clone()), Some("openai/gpt-5.4-mini"));
        assert_eq!(
            agent.create_for("Hex research · Model", deadline, &cancel),
            Err(Failure::ModelFailed),
            "{error}"
        );
        assert_eq!(server.join().unwrap().len(), 1);
    }
}

#[test]
fn prompt_model_errors_map_to_the_model_failure() {
    let _lab = LabGuard::enable();
    let cancel = AtomicBool::new(false);
    let deadline = Deadline::after(Duration::from_secs(30));
    for (status, error) in [
        (
            400,
            serde_json::json!({"_tag": "ModelNotFoundError", "message": "missing"}),
        ),
        (
            404,
            serde_json::json!({"_tag": "ModelNotFoundError", "message": "missing"}),
        ),
        (
            400,
            serde_json::json!({"_tag": "UnsupportedModelError", "message": "missing"}),
        ),
        (
            400,
            serde_json::json!({
                "_tag": "InvalidRequestError",
                "message": "Model not found: openai/gpt-5.4-mini"
            }),
        ),
    ] {
        let mut routes = baseline_routes("ses_test", None, 0, EMPTY_MESSAGES);
        routes.push((
            "POST /api/session/ses_test/prompt".into(),
            status,
            error.to_string(),
        ));
        let (url, server) = serve(routes);
        let agent = OpenCodeAgent::new().with_service(fixture(&url));
        assert_eq!(
            agent.ask_for("ses_test", "prompt", deadline, &cancel),
            Err(Failure::ModelFailed),
            "{status} {error}"
        );
        assert_eq!(server.join().unwrap().len(), 3);
    }
}

#[test]
fn ask_polls_and_reads_the_final_assistant_text() {
    let _lab = LabGuard::enable();
    let final_messages = format!(
        r#"{{"data":[{}],"cursor":{{"previous":null,"next":null}}}}"#,
        message(
            "msg_new",
            20,
            "stop",
            "Question: Where is the launch doc?\nIn Confluence."
        )
    );
    let mut routes = baseline_routes("ses_test", None, 0, EMPTY_MESSAGES);
    routes.extend([
        (
            "POST /api/session/ses_test/prompt".into(),
            200,
            r#"{"data":{"id":"msg_prompt"}}"#.into(),
        ),
        completed_session("ses_test", "succeeded"),
        (
            "GET /api/session/ses_test/message?order=desc&limit=8&type=assistant".into(),
            200,
            final_messages,
        ),
    ]);
    let (url, server) = serve(routes);
    let agent = OpenCodeAgent::new().with_service(fixture(&url));
    let answer = agent
        .ask_for(
            "ses_test",
            "Research prompt",
            Deadline::after(Duration::from_secs(30)),
            &AtomicBool::new(false),
        )
        .unwrap();
    assert_eq!(
        answer.text,
        "Question: Where is the launch doc?\nIn Confluence."
    );
    let received = server.join().unwrap();
    assert_eq!(received.len(), 5);
    let prompt: Value = serde_json::from_slice(&received[2].1).unwrap();
    assert_eq!(prompt["text"], "Research prompt");
}

#[test]
fn ask_reports_the_answering_model_from_the_final_message() {
    let _lab = LabGuard::enable();
    let final_messages = r#"{"data":[{"id":"msg_new","type":"assistant","time":{"created":20},"model":{"providerID":"anthropic","id":"claude-sonnet-4-5","variant":"high"},"finish":"stop","content":[{"type":"text","text":"Question: What is next?\nThe answer."}]}],"cursor":{"previous":null,"next":null}}"#.to_owned();
    let mut routes = baseline_routes("ses_test", None, 0, EMPTY_MESSAGES);
    routes.extend([
        (
            "POST /api/session/ses_test/prompt".into(),
            200,
            r#"{"data":{"id":"msg_prompt"}}"#.into(),
        ),
        completed_session("ses_test", "succeeded"),
        (
            "GET /api/session/ses_test/message?order=desc&limit=8&type=assistant".into(),
            200,
            final_messages,
        ),
    ]);
    let (url, server) = serve(routes);
    let agent = OpenCodeAgent::new().with_service(fixture(&url));
    let answer = agent
        .ask_for(
            "ses_test",
            "Research prompt",
            Deadline::after(Duration::from_secs(30)),
            &AtomicBool::new(false),
        )
        .unwrap();
    assert_eq!(
        answer.model,
        Some(ModelRef {
            provider: "anthropic".into(),
            id: "claude-sonnet-4-5".into(),
        })
    );
    assert_eq!(
        answer.model.unwrap().to_string(),
        "anthropic/claude-sonnet-4-5"
    );
    server.join().unwrap();
}

#[test]
fn ask_maps_empty_answer_reused_history_model_failure_timeout_and_session_loss() {
    let _lab = LabGuard::enable();
    let cancel = AtomicBool::new(false);
    let deadline = Deadline::after(Duration::from_secs(30));

    // A reused session whose new run yields no assistant text must not return
    // the previous answer or error.
    for old_finish in ["stop", "error"] {
        let old_messages = if old_finish == "error" {
            r#"{"data":[{"id":"msg_old","type":"assistant","time":{"created":10},"finish":"error","error":{"message":"old"},"content":[{"type":"text","text":"Old answer"}]}],"cursor":{"previous":null,"next":null}}"#.to_owned()
        } else {
            format!(
                r#"{{"data":[{}],"cursor":{{"previous":null,"next":null}}}}"#,
                message("msg_old", 10, "stop", "Old answer")
            )
        };
        let mut routes = baseline_routes("ses_test", Some("succeeded"), 100, &old_messages);
        routes.extend([
            (
                "POST /api/session/ses_test/prompt".into(),
                200,
                r#"{"data":{"id":"msg_prompt"}}"#.into(),
            ),
            completed_session("ses_test", "succeeded"),
            (
                "GET /api/session/ses_test/message?order=desc&limit=8&type=assistant".into(),
                200,
                old_messages,
            ),
        ]);
        let (url, server) = serve(routes);
        let agent = OpenCodeAgent::new().with_service(fixture(&url));
        assert_eq!(
            agent.ask_for("ses_test", "prompt", deadline, &cancel),
            Err(Failure::EmptyAnswer),
            "old {old_finish} history must be filtered"
        );
        assert_eq!(server.join().unwrap().len(), 5);
    }

    // New text after an old error message is the answer; the old error is ignored.
    let old_error = r#"{"data":[{"id":"msg_old","type":"assistant","time":{"created":10},"finish":"error","error":{"message":"old"},"content":[]}],"cursor":{"previous":null,"next":null}}"#.to_owned();
    let new_after_old = format!(
        r#"{{"data":[{},{}],"cursor":{{"previous":null,"next":null}}}}"#,
        message("msg_new", 20, "stop", "Fresh answer"),
        r#"{"id":"msg_old","type":"assistant","time":{"created":10},"finish":"error","error":{"message":"old"},"content":[]}"#
    );
    let mut routes = baseline_routes("ses_test", Some("succeeded"), 100, &old_error);
    routes.extend([
        (
            "POST /api/session/ses_test/prompt".into(),
            200,
            r#"{"data":{"id":"msg_prompt"}}"#.into(),
        ),
        completed_session("ses_test", "succeeded"),
        (
            "GET /api/session/ses_test/message?order=desc&limit=8&type=assistant".into(),
            200,
            new_after_old,
        ),
    ]);
    let (url, server) = serve(routes);
    let agent = OpenCodeAgent::new().with_service(fixture(&url));
    assert_eq!(
        agent.ask_for("ses_test", "prompt", deadline, &cancel),
        Ok(Answer {
            text: "Fresh answer".to_owned(),
            model: None,
        })
    );
    server.join().unwrap();

    // A model error message from the new run maps to ModelFailed.
    let model_error = r#"{"data":[{"id":"msg_error","type":"assistant","time":{"created":20},"finish":"error","error":{"message":"model"},"content":[]}],"cursor":{"previous":null,"next":null}}"#.to_owned();
    let mut routes = baseline_routes("ses_test", None, 0, EMPTY_MESSAGES);
    routes.extend([
        (
            "POST /api/session/ses_test/prompt".into(),
            200,
            r#"{"data":{"id":"msg_prompt"}}"#.into(),
        ),
        completed_session("ses_test", "succeeded"),
        (
            "GET /api/session/ses_test/message?order=desc&limit=8&type=assistant".into(),
            200,
            model_error,
        ),
    ]);
    let (url, server) = serve(routes);
    let agent = OpenCodeAgent::new().with_service(fixture(&url));
    assert_eq!(
        agent.ask_for("ses_test", "prompt", deadline, &cancel),
        Err(Failure::ModelFailed)
    );
    server.join().unwrap();

    // Empty new answer on a fresh session maps to EmptyAnswer.
    let mut routes = baseline_routes("ses_test", None, 0, EMPTY_MESSAGES);
    routes.extend([
        (
            "POST /api/session/ses_test/prompt".into(),
            200,
            r#"{"data":{"id":"msg_prompt"}}"#.into(),
        ),
        completed_session("ses_test", "succeeded"),
        (
            "GET /api/session/ses_test/message?order=desc&limit=8&type=assistant".into(),
            200,
            EMPTY_MESSAGES.to_owned(),
        ),
    ]);
    let (url, server) = serve(routes);
    let agent = OpenCodeAgent::new().with_service(fixture(&url));
    assert_eq!(
        agent.ask_for("ses_test", "prompt", deadline, &cancel),
        Err(Failure::EmptyAnswer)
    );
    server.join().unwrap();

    // Session loss while prompting maps to SessionLost.
    let mut routes = baseline_routes("ses_test", None, 0, EMPTY_MESSAGES);
    routes.push((
        "POST /api/session/ses_test/prompt".into(),
        404,
        r#"{"_tag":"SessionNotFoundError","message":"missing"}"#.into(),
    ));
    let (url, server) = serve(routes);
    let agent = OpenCodeAgent::new().with_service(fixture(&url));
    assert_eq!(
        agent.ask_for("ses_test", "prompt", deadline, &cancel),
        Err(Failure::SessionLost)
    );
    server.join().unwrap();

    // An expired overall deadline maps to TimedOut before any work.
    let (url, server) = serve(vec![]);
    let agent = OpenCodeAgent::new().with_service(fixture(&url));
    assert_eq!(
        agent.ask_for(
            "ses_test",
            "prompt",
            Deadline::after(Duration::ZERO),
            &cancel
        ),
        Err(Failure::TimedOut)
    );
    server.join().unwrap();
}

#[test]
fn ask_maps_a_transport_deadline_to_timed_out() {
    let _lab = LabGuard::enable();
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/", listener.local_addr().unwrap());
    let agent = OpenCodeAgent::new().with_service(fixture(&url));
    assert_eq!(
        agent.ask_for(
            "ses_test",
            "prompt",
            Deadline::after(Duration::from_millis(150)),
            &AtomicBool::new(false),
        ),
        Err(Failure::TimedOut),
        "a loopback read that outlives the deadline is classified as a timeout"
    );
    drop(listener);
}

#[test]
fn missing_service_kinds_map_to_not_running_and_outdated() {
    assert_eq!(map_missing(Missing::NotRunning), Failure::NotRunning);
    assert_eq!(map_missing(Missing::Outdated), Failure::Outdated);
}

#[test]
fn discovery_maps_missing_registration_and_outdated_service() {
    let _lab = LabGuard::enable();
    let root = std::env::temp_dir().join(format!(
        "hex-research-discovery-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    let _home = StateHome::set(&root);
    let deadline = Deadline::after(Duration::from_secs(30));
    let cancel = AtomicBool::new(false);
    let agent = OpenCodeAgent::new();

    // No registration at all: the adapter reports OpenCode isn't running.
    assert_eq!(
        agent.create_for("Hex research · Missing", deadline, &cancel),
        Err(Failure::NotRunning)
    );

    // A registered loopback service that lacks /api/info is outdated.
    let state = root.join("opencode");
    std::fs::create_dir_all(&state).unwrap();
    let (url, server) = serve(vec![("GET /api/info".into(), 404, "Not Found".into())]);
    register(&state, "service.json", &url, 42);
    assert_eq!(
        agent.create_for("Hex research · Outdated", deadline, &cancel),
        Err(Failure::Outdated)
    );
    server.join().unwrap();
    drop(_home);
    let _ = std::fs::remove_dir_all(&root);
}

fn post_interrupt_with(agent: impl FnOnce(&str) -> OpenCodeAgent) {
    let (url, server) = serve(vec![(
        "POST /api/session/ses_test/interrupt?resume=false".into(),
        200,
        r#"{"interrupted":false}"#.into(),
    )]);
    assert_eq!(agent(&url).interrupt(&session("ses_test")), Ok(()));
    let received = server.join().unwrap();
    assert_eq!(received.len(), 1);
    assert!(
        received[0]
            .0
            .starts_with("POST /api/session/ses_test/interrupt?resume=false HTTP/1.1")
    );
}

#[test]
fn interrupt_posts_with_resume_false() {
    let _lab = LabGuard::enable();
    post_interrupt_with(|url| OpenCodeAgent::new().with_service(fixture(url)));
}

#[test]
fn interrupt_posts_when_the_lab_is_off() {
    post_interrupt_with(|url| OpenCodeAgent::new().with_service(fixture(url)));
}

#[test]
fn interrupt_reports_session_not_found_on_404() {
    let _lab = LabGuard::enable();
    let (url, server) = serve(vec![
        (
            "POST /api/session/ses_test/interrupt?resume=false".into(),
            404,
            r#"{"_tag":"SessionNotFoundError","message":"missing"}"#.into(),
        ),
        (
            "POST /api/session/ses_test/interrupt?resume=false".into(),
            404,
            "Not Found".into(),
        ),
    ]);
    let agent = OpenCodeAgent::new().with_service(fixture(&url));
    assert_eq!(
        agent.interrupt(&session("ses_test")),
        Err(Failure::SessionLost)
    );
    assert_eq!(agent.interrupt(&session("ses_test")), Ok(()));
    let received = server.join().unwrap();
    assert_eq!(received.len(), 2);
}

#[test]
fn interrupt_posts_while_quitting_in_a_clean_child_process() {
    if std::env::var_os("HEX_RESEARCH_QUIT_INTERRUPT_CHILD").is_none() {
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "meeting::research::opencode::tests::interrupt_posts_while_quitting_in_a_clean_child_process",
                "--nocapture",
            ])
            .env("HEX_RESEARCH_QUIT_INTERRUPT_CHILD", "1")
            .status()
            .unwrap();
        assert!(status.success());
        return;
    }
    crate::desktop::process_exit::begin_quitting_for_test();
    assert!(crate::desktop::process_exit::quitting());
    assert!(!crate::meeting::research::lab_enabled());
    post_interrupt_with(|url| OpenCodeAgent::new().with_service(fixture(url)));
}

#[test]
fn interrupt_is_best_effort_bounded_when_the_service_stalls() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/", listener.local_addr().unwrap());
    let server = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut request = [0u8; 512];
        let _ = std::io::Read::read(&mut stream, &mut request);
        std::thread::sleep(Duration::from_millis(2_500));
    });
    let agent = OpenCodeAgent::new().with_service(fixture(&url));
    let started = Instant::now();
    assert_eq!(agent.interrupt(&session("ses_test")), Ok(()));
    assert!(
        started.elapsed() < Duration::from_secs(4),
        "interrupt exceeded its short budget: {:?}",
        started.elapsed()
    );
    server.join().unwrap();
}

#[test]
fn outcomes_failed_interrupted_and_empty_final_answers_map_clearly() {
    let _lab = LabGuard::enable();
    let cancel = AtomicBool::new(false);
    let deadline = Deadline::after(Duration::from_secs(30));

    for (outcome, expected) in [
        ("failed", Failure::ModelFailed),
        ("interrupted", Failure::Cancelled),
    ] {
        let mut routes = baseline_routes("ses_test", None, 0, EMPTY_MESSAGES);
        routes.extend([
            (
                "POST /api/session/ses_test/prompt".into(),
                200,
                r#"{"data":{"id":"msg_prompt"}}"#.into(),
            ),
            completed_session("ses_test", outcome),
        ]);
        let (url, server) = serve(routes);
        let agent = OpenCodeAgent::new().with_service(fixture(&url));
        assert_eq!(
            agent.ask_for("ses_test", "prompt", deadline, &cancel),
            Err(expected),
            "outcome {outcome}"
        );
        assert_eq!(server.join().unwrap().len(), 4);
    }

    // Polling fallback also maps a failed outcome instead of falling through
    // to an empty answer.
    let old_messages = format!(
        r#"{{"data":[{}],"cursor":{{"previous":null,"next":null}}}}"#,
        message("msg_old", 10, "stop", "Old answer")
    );
    let mut routes = baseline_routes("ses_test", Some("succeeded"), 100, &old_messages);
    routes.extend([
        (
            "POST /api/session/ses_test/prompt".into(),
            200,
            r#"{"data":{"id":"msg_prompt"}}"#.into(),
        ),
        (
            "GET /api/session/ses_test".into(),
            200,
            r#"{"data":{"outcome":"failed","time":{"created":1,"updated":200}}}"#.into(),
        ),
    ]);
    let (url, server) = serve(routes);
    let agent = OpenCodeAgent::new().with_service(fixture(&url));
    assert_eq!(
        agent.ask_for("ses_test", "prompt", deadline, &cancel),
        Err(Failure::ModelFailed)
    );
    assert_eq!(server.join().unwrap().len(), 4);

    // A final stop message with empty text must not fall back to earlier
    // tool-call intermediate text.
    let tool_then_empty = format!(
        r#"{{"data":[{},{}],"cursor":{{"previous":null,"next":null}}}}"#,
        message("msg_final", 20, "stop", ""),
        message("msg_tool", 10, "tool-calls", "Searching the workspace...")
    );
    let mut routes = baseline_routes("ses_test", None, 0, EMPTY_MESSAGES);
    routes.extend([
        (
            "POST /api/session/ses_test/prompt".into(),
            200,
            r#"{"data":{"id":"msg_prompt"}}"#.into(),
        ),
        completed_session("ses_test", "succeeded"),
        (
            "GET /api/session/ses_test/message?order=desc&limit=8&type=assistant".into(),
            200,
            tool_then_empty,
        ),
    ]);
    let (url, server) = serve(routes);
    let agent = OpenCodeAgent::new().with_service(fixture(&url));
    assert_eq!(
        agent.ask_for("ses_test", "prompt", deadline, &cancel),
        Err(Failure::EmptyAnswer)
    );
    assert_eq!(server.join().unwrap().len(), 5);
}

#[test]
fn session_start_and_post_session_request_failures_are_distinct() {
    let _lab = LabGuard::enable();
    let cancel = AtomicBool::new(false);
    let deadline = Deadline::after(Duration::from_secs(30));

    // Session creation failure keeps the session-start copy.
    let (url, server) = serve(vec![
        (
            "GET /api/session?order=desc&limit=50".into(),
            200,
            r#"{"data":[{"id":"ses_ws","time":{"updated":1},"location":{"directory":"/p/a"}}],"cursor":{"previous":null,"next":null}}"#.into(),
        ),
        ("POST /api/session".into(), 500, "nope".into()),
    ]);
    let agent = OpenCodeAgent::new().with_service(fixture(&url));
    assert_eq!(
        agent.create_for("Hex research · Broken", deadline, &cancel),
        Err(Failure::SessionFailed)
    );
    assert_eq!(server.join().unwrap().len(), 2);

    // A post-session prompt failure is not misreported as a session start failure.
    let mut routes = baseline_routes("ses_test", None, 0, EMPTY_MESSAGES);
    routes.push((
        "POST /api/session/ses_test/prompt".into(),
        500,
        "nope".into(),
    ));
    let (url, server) = serve(routes);
    let agent = OpenCodeAgent::new().with_service(fixture(&url));
    assert_eq!(
        agent.ask_for("ses_test", "prompt", deadline, &cancel),
        Err(Failure::RequestFailed)
    );
    assert_eq!(server.join().unwrap().len(), 3);

    // A message-read failure after a completed run is also RequestFailed.
    let mut routes = baseline_routes("ses_test", None, 0, EMPTY_MESSAGES);
    routes.extend([
        (
            "POST /api/session/ses_test/prompt".into(),
            200,
            r#"{"data":{"id":"msg_prompt"}}"#.into(),
        ),
        completed_session("ses_test", "succeeded"),
        (
            "GET /api/session/ses_test/message?order=desc&limit=8&type=assistant".into(),
            500,
            "nope".into(),
        ),
    ]);
    let (url, server) = serve(routes);
    let agent = OpenCodeAgent::new().with_service(fixture(&url));
    assert_eq!(
        agent.ask_for("ses_test", "prompt", deadline, &cancel),
        Err(Failure::RequestFailed)
    );
    assert_eq!(server.join().unwrap().len(), 5);
}
