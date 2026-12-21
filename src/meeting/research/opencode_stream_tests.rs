use std::io::{BufRead, BufReader, Read, Write};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use serde_json::Value;

use super::test_support::{EMPTY_MESSAGES, baseline_routes, completed_session, message, session};
use super::*;
use crate::desktop::opencode_service::tests::{fixture, serve};
use crate::meeting::research::{
    Agent, AgentUpdate, Card, CardStatus, Deadline, LabGuard, Progress, RequestContext,
    ResearchSource,
};

fn parsed_card(reply: &crate::meeting::research::Answer) -> Card {
    let mut card = Card::working(None);
    card.apply_reply(None, reply.clone()).expect("answer");
    card
}

fn ask_loopback(reply: &str) -> crate::meeting::research::Answer {
    let final_messages = format!(
        r#"{{"data":[{}],"cursor":{{"previous":null,"next":null}}}}"#,
        message("msg_answer", 20, "stop", reply)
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
    let gate = std::sync::Mutex::new(());
    let cancel = AtomicBool::new(false);
    let reply = agent
        .ask(
            &session("ses_test"),
            "Research prompt",
            RequestContext::new(Deadline::after(Duration::from_secs(30)), &cancel, &gate),
            &mut |_| {},
        )
        .unwrap();
    server.join().unwrap();
    reply
}

fn serve_then_cancel(
    routes: Vec<(String, u16, String)>,
    cancel: Arc<AtomicBool>,
) -> (String, std::thread::JoinHandle<Vec<String>>) {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/", listener.local_addr().unwrap());
    let server = std::thread::spawn(move || {
        let mut received = Vec::new();
        for (start, status, response) in routes {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let mut reader = BufReader::new(&mut stream);
            let mut headers = String::new();
            loop {
                let mut line = String::new();
                assert!(reader.read_line(&mut line).unwrap() > 0);
                if line == "\r\n" {
                    break;
                }
                headers.push_str(&line);
            }
            assert!(
                headers.starts_with(&format!("{start} HTTP/1.1\r\n")),
                "{headers}"
            );
            let length: usize = headers
                .lines()
                .find_map(|line| {
                    let (key, value) = line.split_once(':')?;
                    key.eq_ignore_ascii_case("content-length")
                        .then(|| value.trim().parse().unwrap())
                })
                .unwrap_or(0);
            let mut body = vec![0; length];
            reader.read_exact(&mut body).unwrap();
            write!(
                stream,
                "HTTP/1.1 {status} Fixture\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{response}",
                response.len()
            )
            .unwrap();
            received.push(headers);
        }
        cancel.store(true, Ordering::Release);
        received
    });
    (url, server)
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
        reply.text,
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

#[test]
fn loopback_reply_sources_parse_edges_and_keep_unparsed_text_readable() {
    let _lab = LabGuard::enable();
    let raw = "Question: Where is the launch doc?\nIn Confluence.\n\nSources:\n\
               - Confluence: Launch plan — https://example.com/launch\n\
               - Workspace: docs/launch.md\n\
               - [Design notes](https://example.com/notes)\n\
               - https://example.com/bare";
    let card = parsed_card(&ask_loopback(raw));
    assert_eq!(card.question.as_deref(), Some("Where is the launch doc?"));
    assert_eq!(
        card.status,
        CardStatus::Complete {
            answer: "In Confluence.".into(),
            model: None,
            sources: vec![
                ResearchSource {
                    service: "Confluence".into(),
                    title: "Launch plan".into(),
                    link: Some("https://example.com/launch".into()),
                },
                ResearchSource {
                    service: "Workspace".into(),
                    title: "docs/launch.md".into(),
                    link: None,
                },
                ResearchSource {
                    service: "example.com".into(),
                    title: "Design notes".into(),
                    link: Some("https://example.com/notes".into()),
                },
                ResearchSource {
                    service: "example.com".into(),
                    title: "example.com".into(),
                    link: Some("https://example.com/bare".into()),
                },
            ],
        }
    );

    let raw = "Answer.\n\n## Sources\n\
               1. **Confluence**: Launch plan — <https://example.com/launch>\n\
               2. [Docs](https://example.com/docs)";
    let card = parsed_card(&ask_loopback(raw));
    assert_eq!(
        card.status,
        CardStatus::Complete {
            answer: "Answer.".into(),
            model: None,
            sources: vec![
                ResearchSource {
                    service: "Confluence".into(),
                    title: "Launch plan".into(),
                    link: Some("https://example.com/launch".into()),
                },
                ResearchSource {
                    service: "example.com".into(),
                    title: "Docs".into(),
                    link: Some("https://example.com/docs".into()),
                },
            ],
        }
    );

    let raw = "The answer.\n\nSources:\n- not a source line\n- Confluence: Launch plan";
    let card = parsed_card(&ask_loopback(raw));
    assert_eq!(
        card.status,
        CardStatus::Complete {
            answer: raw.into(),
            model: None,
            sources: Vec::new(),
        }
    );

    let raw = "The answer.\n\nSources:\n- Local: secret — file:///tmp/secret";
    let card = parsed_card(&ask_loopback(raw));
    assert_eq!(
        card.status,
        CardStatus::Complete {
            answer: "The answer.".into(),
            model: None,
            sources: vec![ResearchSource {
                service: "Local".into(),
                title: "secret — file:///tmp/secret".into(),
                link: None,
            }],
        }
    );

    let raw = "The answer.\n\nSources:\n\n";
    let card = parsed_card(&ask_loopback(raw));
    assert_eq!(
        card.status,
        CardStatus::Complete {
            answer: "The answer.".into(),
            model: None,
            sources: Vec::new(),
        }
    );
}

#[test]
fn loopback_reply_copy_payload_has_question_answer_and_sources() {
    let _lab = LabGuard::enable();
    let raw = "Question: What did we decide?\n\
               We chose the annual plan.\n\n\
               Sources:\n\
               - Confluence: Launch plan — https://example.com/launch\n\
               - Workspace: docs/plan.md";
    let card = parsed_card(&ask_loopback(raw));
    assert_eq!(
        card.copy_text().as_deref(),
        Some(
            "Question: What did we decide?\n\n\
             We chose the annual plan.\n\n\
             Sources:\n\
             - Confluence: Launch plan — https://example.com/launch\n\
             - Workspace: docs/plan.md"
        )
    );
}

#[test]
fn ask_cancels_while_polling_running_snapshots() {
    let _lab = LabGuard::enable();
    let cancel = Arc::new(AtomicBool::new(false));
    let mut routes = baseline_routes("ses_test", None, 0, EMPTY_MESSAGES);
    routes.extend([
        (
            "POST /api/session/ses_test/prompt".into(),
            200,
            r#"{"data":{"id":"msg_prompt"}}"#.into(),
        ),
        (
            "GET /api/session/ses_test".into(),
            200,
            r#"{"data":{"time":{"created":1,"updated":1}}}"#.into(),
        ),
        (
            "GET /api/session/ses_test/message?order=desc&limit=8&type=assistant".into(),
            200,
            EMPTY_MESSAGES.into(),
        ),
    ]);
    let (url, server) = serve_then_cancel(routes, Arc::clone(&cancel));
    let agent = OpenCodeAgent::new().with_service(fixture(&url));
    let gate = std::sync::Mutex::new(());
    let started = Instant::now();
    let result = agent.ask(
        &session("ses_test"),
        "Research prompt",
        RequestContext::new(Deadline::after(Duration::from_secs(30)), &cancel, &gate),
        &mut |_| {},
    );
    assert_eq!(result, Err(Failure::Cancelled));
    assert!(
        started.elapsed() < Duration::from_secs(1),
        "cancellation interrupted polling promptly: {:?}",
        started.elapsed()
    );
    assert_eq!(server.join().unwrap().len(), 5);
}
