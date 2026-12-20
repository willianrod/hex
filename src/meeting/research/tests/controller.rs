use std::time::{Duration, Instant};

use super::super::*;
use super::support::*;

#[test]
fn controller_creates_one_session_reuses_it_and_shows_answers() {
    let _lab = LabGuard::enable();
    let cards = Cards::default();
    let sink = cards.clone();
    let agent = Arc::new(
        FakeAgent::default()
            .with_asks([
                Ask::Reply("Question: ignored\nFirst answer."),
                Ask::Reply("Question: What is the next launch?\nSecond answer."),
            ])
            .with_creates([Ok("ses_one".into())]),
    );
    let controller = Controller::new(agent.clone(), Arc::new(move |card| sink.push(card)));
    let t0 = Instant::now();
    let meta = metadata();
    let mut entries = vec![mic(0, 1_000, "let me take a look at the billing decision")];
    controller.prime("m", &[]);
    controller.observe("m", &entries, &meta, t0);
    let completed = cards
        .wait_for(Duration::from_secs(2), |card| {
            matches!(
                card,
                Some(Card {
                    status: CardStatus::Complete { .. },
                    ..
                })
            )
        })
        .expect("first answer");
    assert_eq!(
        completed,
        Some(Card {
            save: crate::meeting::research::SaveState::Ready,
            question: Some("at the billing decision".into()),
            status: CardStatus::Complete {
                answer: "First answer.".into(),
                sources: Vec::new(),
                model: None,
            },
        })
    );
    assert_eq!(
        agent.created(),
        vec!["Hex research · Design sync".to_owned()]
    );
    let create_deadlines = agent.create_deadlines();
    let ask_deadlines = agent.ask_deadlines();
    assert_eq!(create_deadlines.len(), 1);
    assert_eq!(
        create_deadlines[0], ask_deadlines[0],
        "session creation and answer share one overall deadline"
    );
    let first = agent.asks();
    assert_eq!(first.len(), 1);
    assert_eq!(first[0].0, "ses_one");
    assert!(first[0].1.contains("at the billing decision"));
    assert!(first[0].1.contains("Weekly design sync"));

    entries.push(mic(2_000, 3_000, "let me take a look"));
    controller.observe(
        "m",
        &entries,
        &meta,
        t0 + TRIGGER_COOLDOWN + Duration::from_secs(1),
    );
    let completed = cards
        .wait_for(Duration::from_secs(2), |card| {
            matches!(
                card,
                Some(Card {
                    status: CardStatus::Complete { answer, .. },
                    ..
                }) if answer == "Second answer."
            )
        })
        .expect("second answer");
    assert_eq!(
        completed.unwrap().question.as_deref(),
        Some("What is the next launch?")
    );
    let asks = agent.asks();
    assert_eq!(asks.len(), 2);
    assert_eq!(asks[0].0, asks[1].0, "the session is reused");
    assert_eq!(agent.created().len(), 1, "only one session is created");
    assert!(!controller.observe("m", &entries, &meta, t0));
}

#[test]
fn controller_keeps_the_answering_model_on_the_completed_card() {
    let _lab = LabGuard::enable();
    let cards = Cards::default();
    let sink = cards.clone();
    let model = ModelRef {
        provider: "anthropic".into(),
        id: "claude-sonnet-4-5".into(),
    };
    let agent = Arc::new(
        FakeAgent::default()
            .with_asks([Ask::Reply("Question: What is next?\nThe answer.")])
            .with_answer_model(Some(model.clone())),
    );
    let controller = Controller::new(agent, Arc::new(move |card| sink.push(card)));
    let meta = metadata();
    let entries = vec![mic(0, 1_000, "let me take a look")];
    controller.prime("m", &[]);
    controller.observe("m", &entries, &meta, Instant::now());
    let completed = cards
        .wait_for(Duration::from_secs(2), |card| {
            matches!(
                card,
                Some(Card {
                    status: CardStatus::Complete { .. },
                    ..
                })
            )
        })
        .expect("completed card");
    assert_eq!(
        completed,
        Some(Card {
            save: crate::meeting::research::SaveState::Ready,
            question: Some("What is next?".into()),
            status: CardStatus::Complete {
                answer: "The answer.".into(),
                model: Some(model),
                sources: Vec::new(),
            },
        })
    );
}

#[test]
fn workspace_and_model_failures_reach_the_card() {
    let _lab = LabGuard::enable();
    for (create, ask, expected) in [
        (
            Err(Failure::WorkspaceUnavailable),
            Ask::Reply("Question: unused\nUnused."),
            Failure::WorkspaceUnavailable,
        ),
        (
            Ok("ses_test".into()),
            Ask::Fail(Failure::ModelFailed),
            Failure::ModelFailed,
        ),
    ] {
        let cards = Cards::default();
        let sink = cards.clone();
        let agent = Arc::new(FakeAgent::default().with_creates([create]).with_asks([ask]));
        let controller = Controller::new(agent, Arc::new(move |card| sink.push(card)));
        let meta = metadata();
        let entries = vec![mic(0, 1_000, "let me take a look")];
        controller.prime("m", &[]);
        controller.observe("m", &entries, &meta, Instant::now());
        let failed = cards
            .wait_for(Duration::from_secs(2), |card| {
                matches!(
                    card,
                    Some(Card {
                        status: CardStatus::Failed(_),
                        ..
                    })
                )
            })
            .expect("failure card");
        assert_eq!(failed.unwrap().status, CardStatus::Failed(expected));
    }
}

#[test]
fn a_new_trigger_cancels_the_old_request_and_replaces_the_card() {
    let _lab = LabGuard::enable();
    let cards = Cards::default();
    let sink = cards.clone();
    let agent = Arc::new(FakeAgent::default().with_asks([
        Ask::WaitCancel,
        Ask::Reply("Question: second\nSecond answer."),
    ]));
    let controller = Controller::new(agent.clone(), Arc::new(move |card| sink.push(card)));
    let t0 = Instant::now();
    let meta = metadata();
    let mut entries = vec![mic(0, 1_000, "let me take a look at first")];
    controller.prime("m", &[]);
    assert!(controller.observe("m", &entries, &meta, t0));
    let started = Instant::now();
    while agent.asks().is_empty() && started.elapsed() < Duration::from_secs(1) {
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(agent.asks().len(), 1);
    entries.push(mic(2_000, 3_000, "let me take a look at second"));
    assert!(controller.observe(
        "m",
        &entries,
        &meta,
        t0 + TRIGGER_COOLDOWN + Duration::from_secs(1)
    ));
    let completed = cards
        .wait_for(Duration::from_secs(2), |card| {
            matches!(
                card,
                Some(Card {
                    status: CardStatus::Complete { answer, .. },
                    ..
                }) if answer == "Second answer."
            )
        })
        .expect("second answer replaces the first");
    assert_eq!(completed.unwrap().question.as_deref(), Some("at second"));
    assert_eq!(agent.interrupted(), vec!["ses_test".to_owned()]);
    let seen: Vec<Option<Card>> = cards.all();
    assert!(seen.iter().any(|card| matches!(
        card,
        Some(Card {
            question: Some(question),
            status: CardStatus::Working { .. },
            save: _,
        }) if question == "at first"
    )));
    assert!(seen.iter().any(|card| matches!(
        card,
        Some(Card {
            question: Some(question),
            status: CardStatus::Working { .. },
            save: _,
        }) if question == "at second"
    )));
}

#[test]
fn failures_flow_to_the_card_and_session_loss_recreates_the_session() {
    let _lab = LabGuard::enable();
    for (ask, expected) in [
        (Ask::Fail(Failure::TimedOut), Failure::TimedOut),
        (Ask::Fail(Failure::ModelFailed), Failure::ModelFailed),
        (Ask::Fail(Failure::EmptyAnswer), Failure::EmptyAnswer),
        (
            Ask::Fail(Failure::ReadOnlyUnverified),
            Failure::ReadOnlyUnverified,
        ),
        (Ask::Fail(Failure::Cancelled), Failure::Cancelled),
    ] {
        let cards = Cards::default();
        let sink = cards.clone();
        let agent = Arc::new(FakeAgent::default().with_asks([ask]));
        let controller = Controller::new(agent, Arc::new(move |card| sink.push(card)));
        let meta = metadata();
        let entries = vec![mic(0, 1_000, "let me take a look")];
        controller.prime("m", &[]);
        controller.observe("m", &entries, &meta, Instant::now());
        let failed = cards
            .wait_for(Duration::from_secs(2), |card| {
                matches!(
                    card,
                    Some(Card {
                        status: CardStatus::Failed(_),
                        ..
                    })
                )
            })
            .expect("failure card");
        assert_eq!(failed.unwrap().status, CardStatus::Failed(expected));
    }

    let cards = Cards::default();
    let sink = cards.clone();
    let agent = Arc::new(
        FakeAgent::default()
            .with_creates([Ok("ses_gone".into()), Ok("ses_new".into())])
            .with_asks([
                Ask::Fail(Failure::SessionLost),
                Ask::Reply("Question: retried\nFresh answer."),
            ]),
    );
    let controller = Controller::new(agent.clone(), Arc::new(move |card| sink.push(card)));
    let t0 = Instant::now();
    let meta = metadata();
    let mut entries = vec![mic(0, 1_000, "let me take a look")];
    controller.prime("m", &[]);
    controller.observe("m", &entries, &meta, t0);
    let failed = cards
        .wait_for(Duration::from_secs(2), |card| {
            matches!(
                card,
                Some(Card {
                    status: CardStatus::Failed(Failure::SessionLost),
                    ..
                })
            )
        })
        .expect("lost session failure");
    assert!(matches!(
        failed.unwrap().status,
        CardStatus::Failed(Failure::SessionLost)
    ));
    entries.push(mic(2_000, 3_000, "let me take a look again"));
    controller.observe(
        "m",
        &entries,
        &meta,
        t0 + TRIGGER_COOLDOWN + Duration::from_secs(1),
    );
    let completed = cards
        .wait_for(Duration::from_secs(2), |card| {
            matches!(
                card,
                Some(Card {
                    status: CardStatus::Complete { answer, .. },
                    ..
                }) if answer == "Fresh answer."
            )
        })
        .expect("retry succeeds");
    assert_eq!(completed.unwrap().question.as_deref(), Some("again"));
    assert_eq!(agent.created().len(), 2);
    assert_eq!(agent.asks()[1].0, "ses_new");
}

#[test]
fn lab_off_stops_matching_and_resets_without_replaying_old_speech() {
    let cards = Cards::default();
    let sink = cards.clone();
    let agent = Arc::new(FakeAgent::default().with_asks([
        Ask::Reply("Question: first\nFirst answer."),
        Ask::Reply("Question: second\nSecond answer."),
    ]));
    let controller = Controller::new(agent.clone(), Arc::new(move |card| sink.push(card)));
    let meta = metadata();
    let t0 = Instant::now();
    let mut entries = vec![mic(0, 1_000, "let me take a look at the old line")];
    assert!(!controller.observe("m", &entries, &meta, t0));
    assert!(agent.created().is_empty() && agent.asks().is_empty());
    assert!(cards.all().is_empty());

    // Turning the lab on baselines the lines already heard: no replay.
    let lab = LabGuard::enable();
    assert!(!controller.observe("m", &entries, &meta, t0));
    assert!(agent.asks().is_empty());
    entries.push(mic(2_000, 3_000, "let me take a look at first"));
    assert!(controller.observe("m", &entries, &meta, t0));
    assert!(
        cards
            .wait_for(Duration::from_secs(2), |card| card.is_some())
            .is_some(),
        "first trigger"
    );
    let started = Instant::now();
    while agent.asks().is_empty() && started.elapsed() < Duration::from_secs(1) {
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(agent.asks().len(), 1);

    // Lab off clears the card and cancels, resetting the detector.
    drop(lab);
    assert!(!controller.observe("m", &entries, &meta, t0));
    assert!(
        cards
            .wait_for(Duration::from_secs(2), |card| card.is_none())
            .is_some(),
        "the card clears when the lab turns off"
    );
    // Turning it back on with the old lines still present must not replay them.
    let _lab = LabGuard::enable();
    assert!(!controller.observe("m", &entries, &meta, t0));
    assert_eq!(agent.asks().len(), 1);

    entries.push(mic(4_000, 5_000, "let me take a look at the new line"));
    assert!(controller.observe(
        "m",
        &entries,
        &meta,
        t0 + TRIGGER_COOLDOWN + Duration::from_secs(1)
    ));
    let started = Instant::now();
    while agent.asks().len() < 2 && started.elapsed() < Duration::from_secs(1) {
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(agent.asks().len(), 2);
    assert!(agent.asks()[1].1.contains("the new line"));
}

#[test]
fn create_failure_and_meeting_change_and_stop_clear_the_card() {
    let _lab = LabGuard::enable();
    let cards = Cards::default();
    let sink = cards.clone();
    let agent = Arc::new(
        FakeAgent::default()
            .with_creates([Err(Failure::NotRunning), Ok("ses_next".into())])
            .with_asks([Ask::Reply("Question: ready\nReady answer.")]),
    );
    let controller = Controller::new(agent.clone(), Arc::new(move |card| sink.push(card)));
    let meta = metadata();
    let entries = vec![mic(0, 1_000, "let me take a look")];
    controller.prime("m", &[]);
    controller.observe("m", &entries, &meta, Instant::now());
    let failed = cards
        .wait_for(Duration::from_secs(2), |card| {
            matches!(
                card,
                Some(Card {
                    status: CardStatus::Failed(Failure::NotRunning),
                    ..
                })
            )
        })
        .expect("create failure card");
    assert!(matches!(
        failed.unwrap().status,
        CardStatus::Failed(Failure::NotRunning)
    ));
    assert!(agent.asks().is_empty());

    // A different meeting clears the card and starts with a fresh session.
    controller.stop();
    let fresh = vec![mic(2_000, 3_000, "let me take a look")];
    controller.observe("other", &fresh, &meta, Instant::now());
    let mut next = fresh;
    next.push(mic(4_000, 5_000, "let me take a look"));
    controller.observe("other", &next, &meta, Instant::now());
    let completed = cards
        .wait_for(Duration::from_secs(2), |card| {
            matches!(
                card,
                Some(Card {
                    status: CardStatus::Complete { answer, .. },
                    ..
                }) if answer == "Ready answer."
            )
        })
        .expect("new meeting answer");
    assert_eq!(completed.unwrap().question.as_deref(), Some("ready"));
    assert_eq!(agent.asks()[0].0, "ses_next");
}

#[test]
fn lab_off_cancels_an_in_flight_request_and_clears_the_card() {
    let lab = LabGuard::enable();
    let cards = Cards::default();
    let sink = cards.clone();
    let agent = Arc::new(FakeAgent::default().with_asks([Ask::WaitCancel]));
    let controller = Controller::new(agent.clone(), Arc::new(move |card| sink.push(card)));
    let meta = metadata();
    let t0 = Instant::now();
    let entries = vec![mic(0, 1_000, "let me take a look")];
    controller.prime("m", &[]);
    assert!(controller.observe("m", &entries, &meta, t0));
    let started = Instant::now();
    while agent.asks().is_empty() && started.elapsed() < Duration::from_secs(1) {
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(agent.asks().len(), 1);

    drop(lab);
    assert!(!controller.observe("m", &entries, &meta, t0 + Duration::from_secs(1)));
    assert_eq!(
        cards
            .wait_for(Duration::from_secs(2), |card| card.is_none())
            .expect("the card clears when the lab turns off"),
        None
    );
    let started = Instant::now();
    while !agent.interrupted().contains(&"ses_test".to_owned())
        && started.elapsed() < Duration::from_secs(1)
    {
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(agent.interrupted().contains(&"ses_test".to_owned()));
    std::thread::sleep(Duration::from_millis(20));
    assert_eq!(
        cards.all().last(),
        Some(&None),
        "a cancelled worker leaves no failure card"
    );
}

#[test]
fn app_quit_clears_the_card_cancels_work_and_best_effort_interrupts_remote() {
    let _lab = LabGuard::enable();
    let cards = Cards::default();
    let sink = cards.clone();
    let agent = Arc::new(FakeAgent::default().with_asks([Ask::WaitCancel]));
    let controller = Controller::new(agent.clone(), Arc::new(move |card| sink.push(card)));
    let meta = metadata();
    let t0 = Instant::now();
    let entries = vec![mic(0, 1_000, "let me take a look")];
    controller.prime("m", &[]);
    assert!(controller.observe("m", &entries, &meta, t0));
    cards
        .wait_for(Duration::from_secs(2), |card| card.is_some())
        .expect("working card");
    let started = Instant::now();
    while agent.asks().is_empty() && started.elapsed() < Duration::from_secs(1) {
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(agent.asks().len(), 1);
    let active = controller
        .inner
        .lock()
        .active
        .clone()
        .expect("active request");
    assert!(!active.cancel.load(Ordering::Acquire));

    cancel_all();
    assert!(active.cancel.load(Ordering::Acquire));
    assert_eq!(
        cards.all().last(),
        Some(&None),
        "app quit invokes the card callback to clear the visible card"
    );
    let state = controller.inner.lock();
    assert!(state.card.is_none(), "controller card state clears on quit");
    assert!(state.active.is_none(), "quit forgets the cancelled request");
    drop(state);
    assert!(
        !controller.observe("m", &entries, &meta, t0 + Duration::from_secs(5)),
        "a quit-halted controller never starts new work"
    );
    let started = Instant::now();
    while !agent.interrupted().contains(&"ses_test".to_owned())
        && started.elapsed() < Duration::from_secs(1)
    {
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(
        agent.interrupted().contains(&"ses_test".to_owned()),
        "quit interrupts the remote research session, not only the local token"
    );
}

#[test]
fn lab_off_and_meeting_change_invalidate_late_finish_results() {
    for branch in ["lab_off", "meeting_change"] {
        let lab = LabGuard::enable();
        let cards = Cards::default();
        let sink = cards.clone();
        let agent = Arc::new(FakeAgent::default().with_asks([Ask::WaitCancel]));
        let controller = Controller::new(agent, Arc::new(move |card| sink.push(card)));
        let meta = metadata();
        let t0 = Instant::now();
        let entries = vec![mic(0, 1_000, "let me take a look at old")];
        controller.prime("m", &[]);
        assert!(controller.observe("m", &entries, &meta, t0));
        let generation = controller.inner.lock().generation;
        if branch == "lab_off" {
            drop(lab);
            assert!(!controller.observe("m", &entries, &meta, t0));
        } else {
            assert!(!controller.observe("other", &entries, &meta, t0));
            drop(lab);
        }
        assert_ne!(
            controller.inner.lock().generation,
            generation,
            "{branch}: old generation invalidated"
        );
        let before = cards.all();
        controller.inner.finish(
            &RequestIdentity {
                generation,
                meeting_id: "m".into(),
            },
            Some(&session("ses_test")),
            Ok(&Answer {
                text: "Question: stale\nStale answer.".into(),
                model: None,
            }),
        );
        assert_eq!(
            cards.all(),
            before,
            "{branch}: a late worker must not repaint the card"
        );
        assert!(
            controller.inner.lock().card.is_none(),
            "{branch}: stale card must stay cleared"
        );
    }
}

#[test]
fn interrupt_session_not_found_forgets_the_session_for_a_later_trigger() {
    let _lab = LabGuard::enable();
    let cards = Cards::default();
    let sink = cards.clone();
    let agent = Arc::new(
        FakeAgent::default()
            .with_creates([Ok("ses_gone".into()), Ok("ses_new".into())])
            .with_asks([
                Ask::WaitCancel,
                Ask::Reply("Question: retried\nFresh answer."),
            ])
            .with_interrupt_results([Err(Failure::SessionLost)]),
    );
    let controller = Controller::new(agent.clone(), Arc::new(move |card| sink.push(card)));
    let meta = metadata();
    let t0 = Instant::now();
    controller.prime("m", &[]);
    let mut entries = vec![mic(0, 1_000, "let me take a look at first")];
    assert!(controller.observe("m", &entries, &meta, t0));
    wait_until(|| !agent.asks().is_empty());

    controller.dismiss();
    wait_until(|| {
        agent.interrupted().contains(&"ses_gone".to_owned())
            && controller.inner.lock().session.is_none()
    });
    assert!(controller.inner.lock().session.is_none());

    entries.push(mic(2_000, 3_000, "let me take a look at retry"));
    assert!(controller.observe("m", &entries, &meta, t0 + Duration::from_secs(5)));
    let completed = cards
        .wait_for(Duration::from_secs(2), |card| {
            matches!(
                card,
                Some(Card {
                    status: CardStatus::Complete { answer, .. },
                    ..
                }) if answer == "Fresh answer."
            )
        })
        .expect("later trigger recreates after interrupt 404");
    assert_eq!(completed.unwrap().question.as_deref(), Some("at retry"));
    assert_eq!(agent.created().len(), 2);
    assert_eq!(agent.asks()[1].0, "ses_new");
}

#[test]
fn closing_cancels_the_request_and_keeps_the_meeting_session_for_a_later_trigger() {
    let _lab = LabGuard::enable();
    let cards = Cards::default();
    let sink = cards.clone();
    let agent = Arc::new(FakeAgent::default().with_asks([
        Ask::WaitCancel,
        Ask::Reply("Question: later\nLater answer."),
    ]));
    let controller = Controller::new(agent.clone(), Arc::new(move |card| sink.push(card)));
    let meta = metadata();
    let t0 = Instant::now();
    controller.prime("m", &[]);
    let mut entries = vec![mic(0, 1_000, "let me take a look at first")];
    assert!(controller.observe("m", &entries, &meta, t0));
    let started = Instant::now();
    while agent.asks().is_empty() && started.elapsed() < Duration::from_secs(1) {
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(agent.asks().len(), 1);

    controller.dismiss();
    let started = Instant::now();
    while !agent.interrupted().contains(&"ses_test".to_owned())
        && started.elapsed() < Duration::from_secs(1)
    {
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(agent.interrupted(), vec!["ses_test".to_owned()]);

    entries.push(mic(2_000, 3_000, "let me take a look at second"));
    assert!(controller.observe("m", &entries, &meta, t0 + Duration::from_secs(5)));
    let completed = cards
        .wait_for(Duration::from_secs(2), |card| {
            matches!(
                card,
                Some(Card {
                    status: CardStatus::Complete { answer, .. },
                    ..
                }) if answer == "Later answer."
            )
        })
        .expect("later trigger succeeds");
    assert_eq!(completed.unwrap().question.as_deref(), Some("at second"));
    assert_eq!(agent.created().len(), 1);
    assert_eq!(agent.asks().len(), 2);
    assert_eq!(agent.asks()[0].0, agent.asks()[1].0);
}
