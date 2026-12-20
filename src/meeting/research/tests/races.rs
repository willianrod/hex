use std::time::{Duration, Instant};

use super::super::*;
use super::support::*;

#[test]
fn superseded_trigger_never_interrupts_a_newer_prompt() {
    let _lab = LabGuard::enable();
    let cards = Cards::default();
    let sink = cards.clone();
    let gate = Arc::new(Gate::default());
    let agent = Arc::new(
        FakeAgent::default()
            .with_interrupt_gate(gate.clone())
            .with_asks([
                Ask::WaitCancel,
                Ask::Reply("Question: third\nThird answer."),
            ]),
    );
    let controller = Controller::new(agent.clone(), Arc::new(move |card| sink.push(card)));
    let meta = metadata();
    let t0 = Instant::now();
    controller.prime("m", &[]);
    let mut entries = vec![mic(0, 1_000, "let me take a look at first")];
    assert!(controller.observe("m", &entries, &meta, t0));
    wait_until(|| !agent.asks().is_empty());

    // T2 supersedes T1 and blocks inside its interrupt of T1's shared session.
    entries.push(mic(2_000, 3_000, "let me take a look at second"));
    assert!(controller.observe(
        "m",
        &entries,
        &meta,
        t0 + TRIGGER_COOLDOWN + Duration::from_secs(1)
    ));
    assert!(gate.wait_entered(), "T2 reached its interrupt");
    // T3 supersedes T2 before T2 ever posts a prompt.
    entries.push(mic(4_000, 5_000, "let me take a look at third"));
    assert!(controller.observe(
        "m",
        &entries,
        &meta,
        t0 + 2 * TRIGGER_COOLDOWN + Duration::from_secs(2)
    ));
    gate.release();
    cards
        .wait_for(Duration::from_secs(2), |card| {
            matches!(
                card,
                Some(Card {
                    status: CardStatus::Complete { answer, .. },
                    ..
                }) if answer == "Third answer."
            )
        })
        .expect("T3 answers after the superseded interrupt");
    let asks = agent.asks();
    assert_eq!(asks.len(), 2, "T2 never prompted: {asks:?}");
    assert!(asks[1].1.contains("at third"));
    assert_eq!(agent.interrupted(), vec!["ses_test"]);
    assert_eq!(
        agent.events(),
        vec![
            "ask ses_test".to_owned(),
            "interrupt ses_test".to_owned(),
            "ask ses_test".to_owned()
        ],
        "the stale interrupt is ordered before T3's prompt"
    );
}

#[test]
fn stale_session_not_found_interrupt_never_clears_a_newer_session() {
    let _lab = LabGuard::enable();
    let cards = Cards::default();
    let sink = cards.clone();
    let gate = Arc::new(Gate::default());
    let agent = Arc::new(
        FakeAgent::default()
            .with_creates([Ok("ses_old".into()), Ok("ses_new".into())])
            .with_interrupt_gate(gate.clone())
            .with_interrupt_results([Err(Failure::SessionLost)])
            .with_asks([
                Ask::WaitCancel,
                Ask::Reply("Question: new\nNew answer."),
                Ask::Reply("Question: newest\nNewest answer."),
            ]),
    );
    let controller = Controller::new(agent.clone(), Arc::new(move |card| sink.push(card)));
    let meta = metadata();
    let t0 = Instant::now();
    controller.prime("m", &[]);
    let entries = vec![mic(0, 1_000, "let me take a look at old")];
    assert!(controller.observe("m", &entries, &meta, t0));
    wait_until(|| !agent.asks().is_empty());

    controller.dismiss();
    assert!(gate.wait_entered(), "dismiss's interrupt is delayed");

    // A different meeting creates a new session while the old interrupt is
    // still stalled before reporting that its session disappeared.
    assert!(!controller.observe("other", &[], &meta, t0));
    assert!(controller.observe("other", &entries, &meta, t0));
    wait_until(|| controller.inner.lock().session.as_ref() == Some(&session("ses_new")));
    gate.release();
    wait_until(|| agent.interrupted().contains(&"ses_old".to_owned()));
    cards
        .wait_for(Duration::from_secs(2), |card| {
            matches!(
                card,
                Some(Card {
                    status: CardStatus::Complete { answer, .. },
                    ..
                }) if answer == "New answer."
            )
        })
        .expect("new session answers after the delayed old interrupt");
    assert_eq!(
        controller.inner.lock().session,
        Some(session("ses_new")),
        "a stale SessionNotFound interrupt must not clear the newer session"
    );

    let mut newer = entries.clone();
    newer.push(mic(2_000, 3_000, "let me take a look at newest"));
    assert!(controller.observe(
        "other",
        &newer,
        &meta,
        t0 + TRIGGER_COOLDOWN + Duration::from_secs(1)
    ));
    cards
        .wait_for(Duration::from_secs(2), |card| {
            matches!(
                card,
                Some(Card {
                    status: CardStatus::Complete { answer, .. },
                    ..
                }) if answer == "Newest answer."
            )
        })
        .expect("newer session answers the next trigger");
    assert_eq!(agent.created().len(), 2);
    assert_eq!(agent.asks()[2].0, "ses_new");
}

#[test]
fn trigger_superseded_while_creating_the_session_never_prompts() {
    let _lab = LabGuard::enable();
    let cards = Cards::default();
    let sink = cards.clone();
    let gate = Arc::new(Gate::default());
    let agent = Arc::new(
        FakeAgent::default()
            .with_create_gate(gate.clone())
            .with_asks([Ask::Reply("Question: third\nThird answer.")]),
    );
    let controller = Controller::new(agent.clone(), Arc::new(move |card| sink.push(card)));
    let meta = metadata();
    let t0 = Instant::now();
    controller.prime("m", &[]);
    let mut entries = vec![mic(0, 1_000, "let me take a look at second")];
    assert!(controller.observe("m", &entries, &meta, t0));
    assert!(gate.wait_entered(), "T2 is still creating its session");
    entries.push(mic(2_000, 3_000, "let me take a look at third"));
    assert!(controller.observe(
        "m",
        &entries,
        &meta,
        t0 + TRIGGER_COOLDOWN + Duration::from_secs(1)
    ));
    gate.release();
    cards
        .wait_for(Duration::from_secs(2), |card| {
            matches!(
                card,
                Some(Card {
                    status: CardStatus::Complete { answer, .. },
                    ..
                }) if answer == "Third answer."
            )
        })
        .expect("T3 reuses the session created by the superseded T2");
    let asks = agent.asks();
    assert_eq!(asks.len(), 1);
    assert!(asks[0].1.contains("at third"));
    assert_eq!(agent.created().len(), 1);
    assert!(agent.interrupted().is_empty());
}

#[test]
fn dismiss_then_immediate_retrigger_orders_the_delayed_interrupt_before_the_prompt() {
    let _lab = LabGuard::enable();
    let cards = Cards::default();
    let sink = cards.clone();
    let gate = Arc::new(Gate::default());
    let agent = Arc::new(
        FakeAgent::default()
            .with_interrupt_gate(gate.clone())
            .with_asks([
                Ask::WaitCancel,
                Ask::Reply("Question: retriggered\nSecond answer."),
            ]),
    );
    let controller = Controller::new(agent.clone(), Arc::new(move |card| sink.push(card)));
    let meta = metadata();
    let t0 = Instant::now();
    controller.prime("m", &[]);
    let mut entries = vec![mic(0, 1_000, "let me take a look at first")];
    assert!(controller.observe("m", &entries, &meta, t0));
    wait_until(|| !agent.asks().is_empty());

    controller.dismiss();
    assert!(gate.wait_entered(), "dismiss's interrupt is delayed");
    entries.push(mic(2_000, 3_000, "let me take a look at second"));
    assert!(controller.observe(
        "m",
        &entries,
        &meta,
        t0 + TRIGGER_COOLDOWN + Duration::from_secs(1)
    ));
    gate.release();
    cards
        .wait_for(Duration::from_secs(2), |card| {
            matches!(
                card,
                Some(Card {
                    status: CardStatus::Complete { answer, .. },
                    ..
                }) if answer == "Second answer."
            )
        })
        .expect("retrigger answers after the delayed dismiss interrupt");
    assert_eq!(
        agent.events(),
        vec![
            "ask ses_test".to_owned(),
            "interrupt ses_test".to_owned(),
            "ask ses_test".to_owned()
        ],
        "the delayed interrupt cannot land after the new prompt"
    );
    assert_eq!(agent.interrupted(), vec!["ses_test"]);
}

#[derive(Clone, Copy, Debug)]
enum Terminal {
    Stop,
    LabOff,
    Close,
    Quit,
}

/// A prompted request superseded by a replacement must still be interrupted
/// when the replacement is cancelled before it consumes the pending interrupt.
fn superseded_request_is_interrupted_on_terminal(terminal: Terminal) {
    let lab = LabGuard::enable();
    let cards = Cards::default();
    let sink = cards.clone();
    let agent = Arc::new(FakeAgent::default().with_asks([Ask::WaitCancel, Ask::WaitCancel]));
    let controller = Controller::new(agent.clone(), Arc::new(move |card| sink.push(card)));
    let meta = metadata();
    let t0 = Instant::now();
    controller.prime("m", &[]);
    let mut entries = vec![mic(0, 1_000, "let me take a look at first")];
    assert!(controller.observe("m", &entries, &meta, t0));
    wait_until(|| !agent.asks().is_empty());

    // Hold the remote gate so the replacement cannot consume the pending
    // interrupt before the terminal path runs.
    let gate = controller
        .inner
        .remote_gate
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    entries.push(mic(2_000, 3_000, "let me take a look at second"));
    assert!(controller.observe(
        "m",
        &entries,
        &meta,
        t0 + TRIGGER_COOLDOWN + Duration::from_secs(1)
    ));
    let mut gate = Some(gate);
    match terminal {
        Terminal::Stop => controller.stop(),
        Terminal::LabOff => {
            drop(lab);
            controller.lab_off();
        }
        Terminal::Close => {
            controller.dismiss();
        }
        Terminal::Quit => {
            let quit = std::thread::spawn(cancel_all);
            std::thread::sleep(Duration::from_millis(50));
            drop(gate.take());
            quit.join().expect("cancel_all thread");
        }
    }
    drop(gate);
    wait_until(|| agent.interrupted().contains(&"ses_test".to_owned()));
    std::thread::sleep(Duration::from_millis(20));
    assert_eq!(
        agent.interrupted(),
        vec!["ses_test".to_owned()],
        "{terminal:?}: the superseded remote request is interrupted once"
    );
}

#[test]
fn stop_after_supersede_interrupts_the_superseded_request() {
    superseded_request_is_interrupted_on_terminal(Terminal::Stop);
}

#[test]
fn lab_off_after_supersede_interrupts_the_superseded_request() {
    superseded_request_is_interrupted_on_terminal(Terminal::LabOff);
}

#[test]
fn close_after_supersede_interrupts_the_superseded_request() {
    superseded_request_is_interrupted_on_terminal(Terminal::Close);
}

#[test]
fn quit_after_supersede_interrupts_the_superseded_request() {
    superseded_request_is_interrupted_on_terminal(Terminal::Quit);
}
