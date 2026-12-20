use std::sync::atomic::AtomicBool;
use std::time::Duration;

use serde_json::Value;

use super::*;
use crate::desktop::opencode_service::tests::{fixture, serve};
use crate::meeting::research::{Agent, AgentUpdate, Deadline, LabGuard, Progress, RequestContext};

const EMPTY_MESSAGES: &str = r#"{"data":[],"cursor":{"previous":null,"next":null}}"#;

fn session(id: &str) -> SessionId {
    SessionId::parse(id).unwrap()
}

fn baseline_routes(
    session: &str,
    outcome: Option<&str>,
    updated: u64,
    messages: &str,
) -> Vec<(String, u16, String)> {
    let info = match outcome {
        Some(outcome) => format!(
            r#"{{"data":{{"outcome":"{outcome}","time":{{"created":1,"updated":{updated}}}}}}}"#
        ),
        None => format!(r#"{{"data":{{"time":{{"created":1,"updated":{updated}}}}}}}"#),
    };
    vec![
        (format!("GET /api/session/{session}"), 200, info),
        (
            format!("GET /api/session/{session}/message?order=desc&limit=8&type=assistant"),
            200,
            messages.to_owned(),
        ),
    ]
}

fn completed_session(session: &str, outcome: &str) -> (String, u16, String) {
    (
        format!("GET /api/session/{session}"),
        200,
        format!(r#"{{"data":{{"outcome":"{outcome}","time":{{"created":1,"updated":200}}}}}}"#),
    )
}

#[test]
fn progress_for_tool_names_friendly_activity_and_hides_raw_tool_names() {
    for (tool, expected) in [
        ("read", Progress::ReadingWorkspace),
        ("glob", Progress::SearchingWorkspace),
        ("grep", Progress::SearchingWorkspace),
        ("websearch", Progress::SearchingWeb),
        ("webfetch", Progress::ReadingWeb),
        ("mystery-tool", Progress::Researching),
    ] {
        assert_eq!(progress_for_tool(tool), expected, "{tool}");
    }
    assert_eq!(progress_for_tool("  READ "), Progress::ReadingWorkspace);
}

#[test]
fn ask_streams_progress_and_answer_snapshots_until_complete() {
    let _lab = LabGuard::enable();
    let tool_message = serde_json::json!({
        "id": "msg_tool",
        "type": "assistant",
        "time": {"created": 10},
        "finish": "tool-calls",
        "content": [
            {"type": "reasoning", "text": "private reasoning"},
            {"type": "text", "text": "Let me search the raw workspace."},
            {
                "type": "tool",
                "name": "grep",
                "state": {"status": "streaming", "input": "secret tool input"},
                "time": {"created": 10}
            }
        ]
    });
    let partial_one = serde_json::json!({
        "id": "msg_answer",
        "type": "assistant",
        "time": {"created": 20},
        "content": [{"type": "text", "text": "Question: What next?\nFirst part"}]
    });
    let partial_two = serde_json::json!({
        "id": "msg_answer",
        "type": "assistant",
        "time": {"created": 20},
        "content": [{"type": "text", "text": "Question: What next?\nFirst part and second part"}]
    });
    let final_message = serde_json::json!({
        "id": "msg_answer",
        "type": "assistant",
        "time": {"created": 20},
        "finish": "stop",
        "content": [{
            "type": "text",
            "text": "Question: What next?\nFirst part and second part.\n\nSources:\n- GitHub: Issue #1 — https://example.com/1"
        }]
    });
    let messages = |items: Vec<Value>| {
        serde_json::json!({"data": items, "cursor": {"previous": null, "next": null}}).to_string()
    };
    let running =
        |updated: u64| format!(r#"{{"data":{{"time":{{"created":1,"updated":{updated}}}}}}}"#);
    let mut routes = baseline_routes("ses_test", None, 0, EMPTY_MESSAGES);
    routes.extend([
        (
            "POST /api/session/ses_test/prompt".into(),
            200,
            r#"{"data":{"id":"msg_prompt"}}"#.into(),
        ),
        completed_session("ses_test", "succeeded"),
    ]);
    // Replace the final completion route with the polled snapshots in order.
    let completion = routes.pop().unwrap();
    routes.extend([
        ("GET /api/session/ses_test".into(), 200, running(1)),
        (
            "GET /api/session/ses_test/message?order=desc&limit=8&type=assistant".into(),
            200,
            messages(vec![tool_message.clone()]),
        ),
        ("GET /api/session/ses_test".into(), 200, running(2)),
        (
            "GET /api/session/ses_test/message?order=desc&limit=8&type=assistant".into(),
            200,
            messages(vec![partial_one, tool_message.clone()]),
        ),
        ("GET /api/session/ses_test".into(), 200, running(3)),
        (
            "GET /api/session/ses_test/message?order=desc&limit=8&type=assistant".into(),
            200,
            messages(vec![partial_two, tool_message.clone()]),
        ),
        completion,
        (
            "GET /api/session/ses_test/message?order=desc&limit=8&type=assistant".into(),
            200,
            messages(vec![final_message, tool_message]),
        ),
    ]);
    let (url, server) = serve(routes);
    let agent = OpenCodeAgent::new().with_service(fixture(&url));
    let gate = std::sync::Mutex::new(());
    let cancel = AtomicBool::new(false);
    let mut updates = Vec::new();
    let reply = agent
        .ask(
            &session("ses_test"),
            "Research prompt",
            RequestContext::new(Deadline::after(Duration::from_secs(30)), &cancel, &gate),
            &mut |update| updates.push(update),
        )
        .unwrap();
    assert_eq!(
        reply,
        "Question: What next?\nFirst part and second part.\n\nSources:\n- GitHub: Issue #1 — https://example.com/1"
    );
    assert_eq!(
        updates,
        vec![
            AgentUpdate::Progress(Progress::SearchingWorkspace),
            AgentUpdate::Progress(Progress::WritingAnswer),
            AgentUpdate::Answer("Question: What next?\nFirst part".into()),
            AgentUpdate::Answer("Question: What next?\nFirst part and second part".into()),
            AgentUpdate::Answer(
                "Question: What next?\nFirst part and second part.\n\nSources:\n- GitHub: Issue #1 — https://example.com/1"
                    .into()
            ),
        ]
    );
    let debug = format!("{updates:?}");
    for raw in [
        "private reasoning",
        "secret tool input",
        "Let me search the raw workspace.",
        "msg_tool",
    ] {
        assert!(!debug.contains(raw), "streamed update leaked {raw:?}");
    }
    assert_eq!(server.join().unwrap().len(), 11);
}
