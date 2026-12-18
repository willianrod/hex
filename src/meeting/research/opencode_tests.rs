use std::sync::atomic::AtomicBool;
use std::time::Duration;

use serde_json::Value;

use super::*;
use crate::desktop::opencode_service::tests::{fixture, serve};
use crate::meeting::research::Agent;

struct LabGuard;

impl LabGuard {
    fn enable() -> Self {
        crate::meeting::research::set_test_lab(true);
        Self
    }
}

impl Drop for LabGuard {
    fn drop(&mut self) {
        crate::meeting::research::set_test_lab(false);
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
    ]);
    let agent = OpenCodeAgent::new().with_service(fixture(&url));
    let id = agent
        .create_session("Hex research · Design sync", None, &AtomicBool::new(false))
        .unwrap();
    assert_eq!(id, "ses_research");
    let received = server.join().unwrap();
    assert_eq!(received.len(), 2);
    let body: Value = serde_json::from_slice(&received[1].1).unwrap();
    assert_eq!(body["title"], "Hex research · Design sync");
    assert_eq!(body["agent"], "plan");
    assert_eq!(body["location"]["directory"], "/p/a");
    let rules = body["permissions"].as_array().unwrap();
    assert_eq!(rules[0]["action"], "*");
    assert_eq!(rules[0]["effect"], "deny");
    assert!(rules.iter().any(|rule| {
        rule["action"] == "read" && rule["effect"] == "allow" && rule["resource"] == "*"
    }));
    assert!(
        rules
            .iter()
            .any(|rule| { rule["action"] == "grep" && rule["effect"] == "allow" })
    );
    let allowed: Vec<&str> = rules
        .iter()
        .filter(|rule| rule["effect"] == "allow")
        .filter_map(|rule| rule["action"].as_str())
        .collect();
    assert_eq!(
        allowed,
        ["read", "glob", "grep", "webfetch", "websearch"],
        "first-pass research allows local read/search and web reads only; no MCP tools or resources"
    );
    assert!(rules.iter().all(|rule| {
        rule["effect"] != "allow"
            || !matches!(
                rule["action"].as_str(),
                Some("edit" | "shell" | "subagent" | "question" | "skill")
            )
    }));
    assert_eq!(READ_ONLY_PERMISSIONS[0].resource, "*");
}

#[test]
fn configured_workspace_skips_session_lookup_and_create_carries_it() {
    let _lab = LabGuard::enable();
    let workspace = std::env::temp_dir().join(format!(
        "hex-research-workspace-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    std::fs::create_dir_all(&workspace).unwrap();
    let (url, server) = serve(vec![(
        "POST /api/session".into(),
        200,
        r#"{"data":{"id":"ses_workspace"}}"#.into(),
    )]);
    let agent = OpenCodeAgent::new()
        .with_workspace(Some(workspace.clone()))
        .with_service(fixture(&url));
    let id = agent
        .create_session("Hex research · Pinned", None, &AtomicBool::new(false))
        .unwrap();
    assert_eq!(id, "ses_workspace");
    let received = server.join().unwrap();
    let body: Value = serde_json::from_slice(&received[0].1).unwrap();
    assert_eq!(
        body["location"]["directory"].as_str().unwrap(),
        workspace.to_string_lossy()
    );
    std::fs::remove_dir_all(workspace).unwrap();
}

#[test]
fn ask_sends_prompt_waits_and_reads_the_final_assistant_text() {
    let _lab = LabGuard::enable();
    let messages = serde_json::json!({
        "data": [
            {
                "type": "assistant",
                "time": {"created": 2, "completed": 3},
                "finish": "stop",
                "content": [
                    {"type": "reasoning", "text": "private thoughts"},
                    {"type": "text", "text": "Question: Where is the launch doc?\nIn Confluence."}
                ]
            },
            {
                "type": "assistant",
                "time": {"created": 1, "completed": 2},
                "finish": "tool-calls",
                "content": [{"type": "tool", "id": "t"}]
            }
        ],
        "cursor": {"previous": null, "next": null}
    })
    .to_string();
    let (url, server) = serve(vec![
        (
            "POST /api/session/ses_test/prompt".into(),
            200,
            r#"{"data":{"id":"msg_1"}}"#.into(),
        ),
        (
            "POST /api/experimental/session/ses_test/wait".into(),
            204,
            String::new(),
        ),
        (
            "GET /api/session/ses_test/message?order=desc&limit=8&type=assistant".into(),
            200,
            messages,
        ),
    ]);
    let agent = OpenCodeAgent::new().with_service(fixture(&url));
    let answer = agent
        .ask(
            "ses_test",
            "Research prompt",
            Duration::from_secs(5),
            &AtomicBool::new(false),
        )
        .unwrap();
    assert_eq!(answer, "Question: Where is the launch doc?\nIn Confluence.");
    let received = server.join().unwrap();
    assert_eq!(received.len(), 3);
    let prompt: Value = serde_json::from_slice(&received[0].1).unwrap();
    assert_eq!(prompt["text"], "Research prompt");
}

#[test]
fn ask_falls_back_to_polling_when_wait_is_missing_and_maps_errors() {
    let _lab = LabGuard::enable();
    let final_message = r#"{"data":[{"type":"assistant","time":{"created":1,"completed":2},"finish":"stop","content":[{"type":"text","text":"Final text"}]}],"cursor":{"previous":null,"next":null}}"#.to_owned();
    let (url, server) = serve(vec![
        (
            "POST /api/session/ses_test/prompt".into(),
            200,
            r#"{"data":{"id":"msg_1"}}"#.into(),
        ),
        (
            "POST /api/experimental/session/ses_test/wait".into(),
            404,
            "Not Found".into(),
        ),
        (
            "GET /api/session/ses_test".into(),
            200,
            r#"{"data":{"outcome":"succeeded"}}"#.into(),
        ),
        (
            "GET /api/session/ses_test/message?order=desc&limit=8&type=assistant".into(),
            200,
            final_message,
        ),
    ]);
    let agent = OpenCodeAgent::new().with_service(fixture(&url));
    assert_eq!(
        agent
            .ask(
                "ses_test",
                "prompt",
                Duration::from_secs(5),
                &AtomicBool::new(false)
            )
            .unwrap(),
        "Final text"
    );
    server.join().unwrap();

    let (url, server) = serve(vec![(
        "POST /api/session/ses_missing/prompt".into(),
        404,
        r#"{"_tag":"SessionNotFoundError","message":"missing"}"#.into(),
    )]);
    let agent = OpenCodeAgent::new().with_service(fixture(&url));
    assert_eq!(
        agent.ask(
            "ses_missing",
            "prompt",
            Duration::from_secs(5),
            &AtomicBool::new(false)
        ),
        Err(Failure::SessionLost)
    );
    server.join().unwrap();

    let (url, server) = serve(vec![
        (
            "POST /api/session/ses_test/prompt".into(),
            200,
            r#"{"data":{"id":"msg_1"}}"#.into(),
        ),
        (
            "POST /api/experimental/session/ses_test/wait".into(),
            204,
            String::new(),
        ),
        (
            "GET /api/session/ses_test/message?order=desc&limit=8&type=assistant".into(),
            200,
            r#"{"data":[],"cursor":{"previous":null,"next":null}}"#.into(),
        ),
    ]);
    let agent = OpenCodeAgent::new().with_service(fixture(&url));
    assert_eq!(
        agent.ask(
            "ses_test",
            "prompt",
            Duration::from_secs(5),
            &AtomicBool::new(false)
        ),
        Err(Failure::EmptyAnswer)
    );
    server.join().unwrap();
}

#[test]
fn interrupt_posts_with_resume_false() {
    let _lab = LabGuard::enable();
    let (url, server) = serve(vec![(
        "POST /api/session/ses_test/interrupt?resume=false".into(),
        200,
        r#"{"interrupted":false}"#.into(),
    )]);
    let agent = OpenCodeAgent::new().with_service(fixture(&url));
    agent.interrupt("ses_test");
    let received = server.join().unwrap();
    assert_eq!(received.len(), 1);
    assert!(
        received[0]
            .0
            .starts_with("POST /api/session/ses_test/interrupt?resume=false HTTP/1.1")
    );
}
