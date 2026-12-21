//! Shared loopback fixture routes and helpers for the OpenCode adapter tests.

use crate::meeting::research::SessionId;

pub(super) const EMPTY_MESSAGES: &str = r#"{"data":[],"cursor":{"previous":null,"next":null}}"#;

pub(super) fn session(id: &str) -> SessionId {
    SessionId::parse(id).unwrap()
}

pub(super) fn baseline_routes(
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

pub(super) fn message(id: &str, created: u64, finish: &str, text: &str) -> String {
    format!(
        r#"{{"id":"{id}","type":"assistant","time":{{"created":{created},"completed":{completed}}},"finish":"{finish}","content":[{{"type":"text","text":{text}}}]}}"#,
        completed = created + 1,
        text = serde_json::to_string(text).unwrap()
    )
}

pub(super) fn completed_session(session: &str, outcome: &str) -> (String, u16, String) {
    (
        format!("GET /api/session/{session}"),
        200,
        format!(r#"{{"data":{{"outcome":"{outcome}","time":{{"created":1,"updated":200}}}}}}"#),
    )
}
