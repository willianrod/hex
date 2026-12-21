use std::time::{Duration, Instant};

use super::super::*;
use super::support::*;

#[test]
fn configured_phrase_changes_apply_to_subsequent_controller_triggers() {
    let _lab = LabGuard::enable();
    let cards = Cards::default();
    let sink = cards.clone();
    let agent = Arc::new(FakeAgent::default().with_asks([
        Ask::Reply("Question: pricing\nPricing answer."),
        Ask::Reply("Question: renewal\nRenewal answer."),
    ]));
    let controller = Controller::new(agent.clone(), Arc::new(move |card| sink.push(card)));
    let meta = metadata();
    let t0 = Instant::now();
    let mut entries = vec![mic(0, 1_000, "check the docs at pricing")];
    controller.prime("m", &[]);
    assert!(controller.observe_with_phrase("m", &entries, &meta, "check the docs", t0));
    cards
        .wait_for(Duration::from_secs(2), |card| {
            matches!(
                card,
                Some(Card {
                    question: Some(question),
                    status: CardStatus::Complete { .. },
                    ..
                }) if question == "at pricing"
            )
        })
        .expect("first configured phrase answer");
    assert!(agent.asks()[0].1.contains("at pricing"));

    entries.push(mic(2_000, 3_000, "Check the docs at renewal"));
    assert!(controller.observe_with_phrase(
        "m",
        &entries,
        &meta,
        "check the docs",
        t0 + TRIGGER_COOLDOWN + Duration::from_secs(1)
    ));
    cards
        .wait_for(Duration::from_secs(2), |card| {
            matches!(
                card,
                Some(Card {
                    question: Some(question),
                    status: CardStatus::Complete { .. },
                    ..
                }) if question == "at renewal"
            )
        })
        .expect("second configured phrase answer");
    assert_eq!(agent.asks().len(), 2);
    assert_eq!(agent.asks()[0].0, agent.asks()[1].0, "session reused");
}

#[test]
fn shortcut_gate_requires_the_lab_and_an_actively_recording_meeting() {
    assert!(!crate::meeting::research::shortcut_active());
    let recording = crate::meeting::active::test_recording();
    assert!(
        !crate::meeting::research::shortcut_active(),
        "a recording with the lab off is not enough"
    );
    {
        let _lab = LabGuard::enable();
        assert!(
            crate::meeting::research::shortcut_active(),
            "an active recording with the lab on opens the shortcut gate"
        );
    }
    assert!(
        !crate::meeting::research::shortcut_active(),
        "turning the lab off closes the gate during a recording"
    );
    drop(recording);
}

#[test]
fn shortcut_trigger_shares_the_session_drives_inferred_question_and_supersedes_inflight() {
    let _lab = LabGuard::enable();
    let _recording = crate::meeting::active::test_recording();
    let cards = Cards::default();
    let sink = cards.clone();
    let agent = Arc::new(
        FakeAgent::default()
            .with_asks([
                Ask::WaitCancel,
                Ask::Reply("Question: What is the billing decision?\nSecond answer."),
                Ask::Reply("Question: renewal\nThird answer."),
            ])
            .with_creates([Ok("ses_shared".into())]),
    );
    let controller = Controller::new(agent.clone(), Arc::new(move |card| sink.push(card)));
    let meta = metadata();
    let t0 = Instant::now();
    let entries = vec![mic(0, 1_000, "let me take a look at old trailing words")];
    controller.prime("m", &[]);
    assert!(controller.observe("m", &entries, &meta, t0));
    let started = Instant::now();
    while agent.asks().is_empty() && started.elapsed() < Duration::from_secs(1) {
        std::thread::sleep(Duration::from_millis(5));
    }

    // The shortcut has no trailing query: it infers the question from the
    // latest transcript and cancels the spoken trigger's in-flight request.
    assert!(controller.trigger_from_shortcut());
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
        .expect("shortcut answer");
    let card = completed.unwrap();
    assert_eq!(
        card.question.as_deref(),
        Some("What is the billing decision?")
    );
    let asks = agent.asks();
    assert_eq!(asks.len(), 2, "second request superseded the first");
    assert_eq!(asks[0].0, asks[1].0, "both triggers reach one session");
    assert_eq!(asks[1].0, "ses_shared");
    assert!(
        asks[1].1.contains("No question was stated."),
        "shortcut infers the question instead of taking trailing words: {}",
        asks[1].1
    );
    assert!(!asks[1].1.contains("Question from the user:"));
    assert_eq!(agent.created().len(), 1);
    assert!(agent.interrupted().contains(&"ses_shared".to_owned()));

    // A spoken trigger after the shortcut still lands in the same session.
    let mut later = entries.clone();
    later.push(mic(2_000, 3_000, "let me take a look at renewal"));
    assert!(controller.observe(
        "m",
        &later,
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
                }) if answer == "Third answer."
            )
        })
        .expect("spoken trigger after shortcut");
    assert_eq!(completed.unwrap().question.as_deref(), Some("at renewal"));
    assert_eq!(agent.asks().len(), 3);
    assert_eq!(agent.asks()[2].0, "ses_shared");
    assert!(agent.asks()[2].1.contains("at renewal"));
    assert_eq!(agent.created().len(), 1);
}

#[test]
fn shortcut_trigger_works_from_the_first_recording_observation() {
    let _lab = LabGuard::enable();
    let _recording = crate::meeting::active::test_recording();
    let cards = Cards::default();
    let sink = cards.clone();
    let agent = Arc::new(FakeAgent::default().with_asks([Ask::Reply(
        "Question: What is the pricing decision?\nPricing answer.",
    )]));
    let controller = Controller::new(agent.clone(), Arc::new(move |card| sink.push(card)));
    let meta = metadata();
    let entries = vec![mic(0, 1_000, "We settled the pricing decision today.")];

    // The target can be activated before the controller has observed the
    // recording, but it is inert until the first observation arrives.
    controller.activate_shortcut();
    assert!(!crate::meeting::research::trigger_from_shortcut());
    assert!(agent.asks().is_empty());

    // The recording capsule's first transcript observation primes the
    // detector and makes the meeting available, so the shortcut triggers
    // immediately without another tick, prime, or one-second wait.
    assert!(!controller.observe("m", &entries, &meta, Instant::now()));
    assert!(crate::meeting::research::trigger_from_shortcut());
    let completed = cards
        .wait_for(Duration::from_secs(2), |card| {
            matches!(
                card,
                Some(Card {
                    status: CardStatus::Complete { answer, .. },
                    ..
                }) if answer == "Pricing answer."
            )
        })
        .expect("first-observation shortcut answer");
    let card = completed.unwrap();
    assert_eq!(
        card.question.as_deref(),
        Some("What is the pricing decision?")
    );
    let asks = agent.asks();
    assert_eq!(asks.len(), 1);
    assert!(asks[0].1.contains("Design sync"));
    assert!(asks[0].1.contains("We settled the pricing decision today."));
    controller.halt();
}

#[test]
fn shortcut_trigger_is_inert_when_idle_lab_off_or_halted() {
    let _lab = LabGuard::enable();
    let cards = Cards::default();
    let sink = cards.clone();
    let agent = Arc::new(FakeAgent::default());
    let controller = Controller::new(agent.clone(), Arc::new(move |card| sink.push(card)));
    let entries = vec![mic(0, 1_000, "let me take a look at pricing")];

    assert!(
        !controller.trigger_from_shortcut(),
        "idle controller before any recording observation does nothing"
    );
    assert!(agent.asks().is_empty());
    controller.prime("m", &entries);
    assert!(!crate::meeting::research::trigger_from_shortcut());
    assert!(
        agent.asks().is_empty(),
        "the global shortcut does nothing without an active recording target"
    );

    let recording = crate::meeting::active::test_recording();
    controller.activate_shortcut();
    assert!(
        crate::meeting::research::trigger_from_shortcut(),
        "the active recording's shortcut triggers"
    );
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
        .expect("active recording request");
    assert!(completed.is_some());
    let asks_before = agent.asks().len();
    controller.deactivate_shortcut();
    assert!(
        !crate::meeting::research::trigger_from_shortcut(),
        "stopping the recording clears the shortcut target"
    );
    assert_eq!(agent.asks().len(), asks_before);

    // An active target is still inert once the recording stops.
    controller.activate_shortcut();
    drop(recording);
    assert!(
        !crate::meeting::research::trigger_from_shortcut(),
        "an idle recording does not trigger"
    );
    assert!(
        !controller.trigger_from_shortcut(),
        "the controller ignores the shortcut while no meeting records"
    );
    assert_eq!(agent.asks().len(), asks_before);
    controller.deactivate_shortcut();

    controller.halt();
    assert!(!controller.trigger_from_shortcut(), "halted is inert");
    assert_eq!(agent.asks().len(), asks_before);

    drop(_lab);
    let controller = Controller::new(agent.clone(), Arc::new(move |_| {}));
    controller.prime("m", &entries);
    assert!(
        !controller.trigger_from_shortcut(),
        "the shortcut is inert while the lab is off"
    );
    assert_eq!(agent.asks().len(), asks_before);
}

#[test]
fn shortcut_rechecks_lab_halted_and_recording_under_the_controller_lock() {
    let lab = LabGuard::enable();
    let recording = crate::meeting::active::test_recording();
    let cards = Cards::default();
    let sink = cards.clone();
    let agent = Arc::new(FakeAgent::default().with_asks([
        Ask::Reply("Question: never\nNever answer."),
        Ask::Reply("Question: never\nNever answer."),
    ]));
    let controller = Controller::new(agent.clone(), Arc::new(move |update| sink.push(update)));
    let meta = metadata();
    controller.prime("m", &[]);

    // The outer shortcut gate can pass just before lab-off reconciliation
    // clears work; the recheck under the controller lock must reject it.
    drop(lab);
    reconcile_lab(false);
    let updates_before = cards.updates().len();
    assert!(
        !controller.inner.trigger_from_shortcut_rechecked(),
        "a lab-off reconciliation after the precheck must not start research"
    );
    assert_eq!(
        cards.updates().len(),
        updates_before,
        "no stale working card is emitted after lab off"
    );
    assert!(agent.asks().is_empty(), "no request starts after lab off");
    assert!(controller.inner.lock().active.is_none());
    assert!(controller.inner.lock().card.is_none());
    let _lab = LabGuard::enable();
    assert!(
        controller.inner.lock().card.is_none(),
        "no stale card reappears after the lab is re-enabled"
    );

    // A halted controller is rejected under the lock even with a meeting.
    controller.halt();
    controller.prepare("m", &meta);
    assert!(!controller.inner.trigger_from_shortcut_rechecked());
    assert!(controller.inner.lock().active.is_none());

    // The active-recording gate is rechecked under the lock too.
    let controller = Controller::new(agent.clone(), Arc::new(|_| {}));
    controller.prepare("m", &meta);
    drop(recording);
    assert!(!controller.inner.trigger_from_shortcut_rechecked());
    assert!(agent.asks().is_empty());
    controller.halt();
}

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
