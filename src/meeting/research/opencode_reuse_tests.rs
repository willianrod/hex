use std::sync::atomic::AtomicBool;
use std::time::Duration;

use super::test_support::{EMPTY_MESSAGES, baseline_routes, message, session};
use super::*;
use crate::desktop::opencode_service::tests::{fixture, serve};
use crate::meeting::research::{Agent, Answer, Deadline, Failure, LabGuard, RequestContext};

fn ask(agent: &OpenCodeAgent, id: &str, prompt: &str) -> Result<Answer, Failure> {
    let gate = std::sync::Mutex::new(());
    let cancel = AtomicBool::new(false);
    let session = session(id);
    agent.ask(
        &session,
        prompt,
        RequestContext::new(Deadline::after(Duration::from_secs(30)), &cancel, &gate),
        &mut |_| {},
    )
}

#[test]
fn polling_fallback_ignores_a_stale_outcome_and_reads_the_new_answer() {
    let _lab = LabGuard::enable();
    let old_messages = format!(
        r#"{{"data":[{}],"cursor":{{"previous":null,"next":null}}}}"#,
        message("msg_old", 10, "stop", "Old answer")
    );
    let final_messages = format!(
        r#"{{"data":[{},{}],"cursor":{{"previous":null,"next":null}}}}"#,
        message("msg_new", 20, "stop", "New answer"),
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
            r#"{"data":{"outcome":"succeeded","time":{"created":1,"updated":100}}}"#.into(),
        ),
        (
            "GET /api/session/ses_test/message?order=desc&limit=8&type=assistant".into(),
            200,
            old_messages.clone(),
        ),
        (
            "GET /api/session/ses_test".into(),
            200,
            r#"{"data":{"outcome":"succeeded","time":{"created":1,"updated":200}}}"#.into(),
        ),
        (
            "GET /api/session/ses_test/message?order=desc&limit=8&type=assistant".into(),
            200,
            final_messages,
        ),
    ]);
    let (url, server) = serve(routes);
    let agent = OpenCodeAgent::new().with_service(fixture(&url));
    assert_eq!(
        ask(&agent, "ses_test", "prompt").unwrap().text,
        "New answer"
    );
    assert_eq!(server.join().unwrap().len(), 7);
}

#[test]
fn reused_session_ignores_stale_succeeded_outcome_until_a_new_idle_completion() {
    let _lab = LabGuard::enable();
    let old_messages = format!(
        r#"{{"data":[{}],"cursor":{{"previous":null,"next":null}}}}"#,
        message("msg_old", 10, "stop", "Old answer")
    );
    let final_messages = format!(
        r#"{{"data":[{},{}],"cursor":{{"previous":null,"next":null}}}}"#,
        message("msg_new", 20, "stop", "New answer"),
        message("msg_old", 10, "stop", "Old answer")
    );
    let routes = vec![
        (
            "GET /api/session/ses_test".into(),
            200,
            r#"{"data":{"outcome":"succeeded","time":{"created":1,"updated":100,"busy":80,"idle":90}}}"#.into(),
        ),
        (
            "GET /api/session/ses_test/message?order=desc&limit=8&type=assistant".into(),
            200,
            old_messages.clone(),
        ),
        (
            "POST /api/session/ses_test/prompt".into(),
            200,
            r#"{"data":{"id":"msg_prompt"}}"#.into(),
        ),
        // While the new prompt is active OpenCode still reports the stale
        // succeeded outcome, bumps updated/busy, and leaves idle from the
        // previous run (idle < busy).
        (
            "GET /api/session/ses_test".into(),
            200,
            r#"{"data":{"outcome":"succeeded","time":{"created":1,"updated":150,"busy":160,"idle":90}}}"#.into(),
        ),
        (
            "GET /api/session/ses_test/message?order=desc&limit=8&type=assistant".into(),
            200,
            old_messages,
        ),
        // The real completion becomes idle at/after busy with a new idle time.
        (
            "GET /api/session/ses_test".into(),
            200,
            r#"{"data":{"outcome":"succeeded","time":{"created":1,"updated":200,"busy":160,"idle":170}}}"#.into(),
        ),
        (
            "GET /api/session/ses_test/message?order=desc&limit=8&type=assistant".into(),
            200,
            final_messages,
        ),
    ];
    let (url, server) = serve(routes);
    let agent = OpenCodeAgent::new().with_service(fixture(&url));
    assert_eq!(
        ask(&agent, "ses_test", "prompt").unwrap().text,
        "New answer"
    );
    assert_eq!(server.join().unwrap().len(), 7);
}

#[test]
fn reused_session_ignores_stale_failed_outcome_while_new_run_is_active() {
    let _lab = LabGuard::enable();
    let final_messages = format!(
        r#"{{"data":[{}],"cursor":{{"previous":null,"next":null}}}}"#,
        message("msg_new", 20, "stop", "Final answer")
    );
    let routes = vec![
        (
            "GET /api/session/ses_test".into(),
            200,
            r#"{"data":{"outcome":"failed","time":{"created":1,"updated":100,"busy":80,"idle":90}}}"#.into(),
        ),
        (
            "GET /api/session/ses_test/message?order=desc&limit=8&type=assistant".into(),
            200,
            EMPTY_MESSAGES.into(),
        ),
        (
            "POST /api/session/ses_test/prompt".into(),
            200,
            r#"{"data":{"id":"msg_prompt"}}"#.into(),
        ),
        (
            "GET /api/session/ses_test".into(),
            200,
            r#"{"data":{"outcome":"failed","time":{"created":1,"updated":150,"busy":160,"idle":90}}}"#.into(),
        ),
        (
            "GET /api/session/ses_test/message?order=desc&limit=8&type=assistant".into(),
            200,
            EMPTY_MESSAGES.into(),
        ),
        (
            "GET /api/session/ses_test".into(),
            200,
            r#"{"data":{"outcome":"succeeded","time":{"created":1,"updated":200,"busy":160,"idle":170}}}"#.into(),
        ),
        (
            "GET /api/session/ses_test/message?order=desc&limit=8&type=assistant".into(),
            200,
            final_messages,
        ),
    ];
    let (url, server) = serve(routes);
    let agent = OpenCodeAgent::new().with_service(fixture(&url));
    assert_eq!(
        ask(&agent, "ses_test", "prompt").unwrap().text,
        "Final answer"
    );
    assert_eq!(server.join().unwrap().len(), 7);
}

#[test]
fn reused_session_failed_completion_needs_a_new_idle_before_reporting_model_failure() {
    let _lab = LabGuard::enable();
    let routes = vec![
        (
            "GET /api/session/ses_test".into(),
            200,
            r#"{"data":{"outcome":"failed","time":{"created":1,"updated":100,"busy":80,"idle":90}}}"#.into(),
        ),
        (
            "GET /api/session/ses_test/message?order=desc&limit=8&type=assistant".into(),
            200,
            EMPTY_MESSAGES.into(),
        ),
        (
            "POST /api/session/ses_test/prompt".into(),
            200,
            r#"{"data":{"id":"msg_prompt"}}"#.into(),
        ),
        (
            "GET /api/session/ses_test".into(),
            200,
            r#"{"data":{"outcome":"failed","time":{"created":1,"updated":150,"busy":160,"idle":90}}}"#.into(),
        ),
        (
            "GET /api/session/ses_test/message?order=desc&limit=8&type=assistant".into(),
            200,
            EMPTY_MESSAGES.into(),
        ),
        (
            "GET /api/session/ses_test".into(),
            200,
            r#"{"data":{"outcome":"failed","time":{"created":1,"updated":200,"busy":160,"idle":170}}}"#.into(),
        ),
    ];
    let (url, server) = serve(routes);
    let agent = OpenCodeAgent::new().with_service(fixture(&url));
    assert_eq!(ask(&agent, "ses_test", "prompt"), Err(Failure::ModelFailed));
    assert_eq!(
        server.join().unwrap().len(),
        6,
        "stale failed outcome keeps polling; only the new idle completion fails"
    );
}

#[test]
fn fresh_session_with_active_null_outcome_keeps_polling_until_completion() {
    let _lab = LabGuard::enable();
    let final_messages = format!(
        r#"{{"data":[{}],"cursor":{{"previous":null,"next":null}}}}"#,
        message("msg_new", 20, "stop", "Fresh answer")
    );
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
            r#"{"data":{"outcome":null,"time":{"created":1,"updated":150,"busy":160,"idle":90}}}"#.into(),
        ),
        (
            "GET /api/session/ses_test/message?order=desc&limit=8&type=assistant".into(),
            200,
            EMPTY_MESSAGES.into(),
        ),
        (
            "GET /api/session/ses_test".into(),
            200,
            r#"{"data":{"outcome":"succeeded","time":{"created":1,"updated":200,"busy":160,"idle":170}}}"#.into(),
        ),
        (
            "GET /api/session/ses_test/message?order=desc&limit=8&type=assistant".into(),
            200,
            final_messages,
        ),
    ]);
    let (url, server) = serve(routes);
    let agent = OpenCodeAgent::new().with_service(fixture(&url));
    assert_eq!(
        ask(&agent, "ses_test", "prompt").unwrap().text,
        "Fresh answer"
    );
    assert_eq!(server.join().unwrap().len(), 7);
}
