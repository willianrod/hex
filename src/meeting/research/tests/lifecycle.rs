use std::sync::atomic::Ordering;
use std::time::Duration;

use super::super::*;
use super::support::*;

#[test]
fn timeout_interrupts_the_remote_session_and_a_later_trigger_recreates_it() {
    let _lab = LabGuard::enable();
    let cards = Cards::default();
    let sink = cards.clone();
    let agent = Arc::new(
        FakeAgent::default()
            .with_creates([Ok("ses_timeout".into()), Ok("ses_retry".into())])
            .with_asks([
                Ask::Fail(Failure::TimedOut),
                Ask::Reply("Question: retried\nSecond answer."),
            ]),
    );
    let controller = Controller::new(agent.clone(), Arc::new(move |update| sink.push(update)));
    let meta = metadata();
    let t0 = Instant::now();
    let mut entries = vec![mic(0, 1_000, "let me take a look at first")];
    controller.prime("m", &[]);
    assert!(controller.observe("m", &entries, &meta, t0));
    let failed = cards
        .wait_for(Duration::from_secs(2), |card| {
            matches!(
                card,
                Some(Card {
                    status: CardStatus::Failed(Failure::TimedOut),
                    ..
                })
            )
        })
        .expect("timeout card");
    assert!(matches!(
        failed.unwrap().status,
        CardStatus::Failed(Failure::TimedOut)
    ));
    wait_until(|| agent.interrupted().contains(&"ses_timeout".to_owned()));

    entries.push(mic(2_000, 3_000, "let me take a look at retry"));
    assert!(controller.observe(
        "m",
        &entries,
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
                }) if answer == "Second answer."
            )
        })
        .expect("retry answer");
    assert_eq!(agent.created().len(), 2, "a timed out session is recreated");
    assert_eq!(agent.asks()[1].0, "ses_retry");
}

#[test]
fn reconcile_lab_off_is_immediate_resets_detector_and_never_replays_off_speech() {
    let lab = LabGuard::enable();
    let cards = Cards::default();
    let sink = cards.clone();
    let agent = Arc::new(FakeAgent::default().with_asks([
        Ask::WaitCancel,
        Ask::Reply("Question: after on\nFresh answer."),
    ]));
    let controller = Controller::new(agent.clone(), Arc::new(move |update| sink.push(update)));
    let meta = metadata();
    let t0 = Instant::now();
    let mut entries = vec![mic(0, 1_000, "let me take a look at first")];
    controller.prime("m", &[]);
    assert!(controller.observe("m", &entries, &meta, t0));
    wait_until(|| !agent.asks().is_empty());

    drop(lab);
    reconcile_lab(false);
    assert_eq!(
        cards
            .wait_for(Duration::from_secs(2), |card| card.is_none())
            .expect("card clears immediately on lab off"),
        None
    );
    wait_until(|| agent.interrupted().contains(&"ses_test".to_owned()));
    assert!(
        controller
            .inner
            .lock()
            .active
            .as_ref()
            .map(|active| active.cancel.load(Ordering::Acquire))
            .unwrap_or(true),
        "in-flight work is cancelled"
    );

    // Speech heard while the lab is off, and even a tick still passing
    // lab_on=true, is never evaluated or replayed when the lab returns.
    entries.push(mic(2_000, 3_000, "let me take a look while off"));
    assert!(!controller.observe("m", &entries, &meta, t0 + Duration::from_secs(1)));
    let _lab = LabGuard::enable();
    assert!(!controller.observe("m", &entries, &meta, t0 + Duration::from_secs(2)));
    assert_eq!(agent.asks().len(), 1, "speech while off never triggers");
    assert!(
        cards.all().last() == Some(&None),
        "no stale card reappears after re-enabling"
    );

    entries.push(mic(4_000, 5_000, "let me take a look after on"));
    assert!(controller.observe(
        "m",
        &entries,
        &meta,
        t0 + TRIGGER_COOLDOWN + Duration::from_secs(3)
    ));
    cards
        .wait_for(Duration::from_secs(2), |card| {
            matches!(
                card,
                Some(Card {
                    status: CardStatus::Complete { answer, .. },
                    ..
                }) if answer == "Fresh answer."
            )
        })
        .expect("new speech after re-enabling triggers");
    assert_eq!(agent.asks().len(), 2);
}

#[test]
fn dismiss_and_new_trigger_invalidate_older_card_updates() {
    let _lab = LabGuard::enable();
    let cards = Cards::default();
    let sink = cards.clone();
    let agent = Arc::new(FakeAgent::default().with_asks([Ask::WaitCancel, Ask::WaitCancel]));
    let controller = Controller::new(agent.clone(), Arc::new(move |update| sink.push(update)));
    let meta = metadata();
    let t0 = Instant::now();
    let mut entries = vec![mic(0, 1_000, "let me take a look at old")];
    controller.prime("m", &[]);
    assert!(controller.observe("m", &entries, &meta, t0));
    let old_generation = controller.generation();

    let closed_generation = controller.dismiss();
    assert!(closed_generation > old_generation);
    controller.inner.finish(
        &RequestIdentity {
            generation: old_generation,
            meeting_id: "m".into(),
        },
        Some(&session("ses_test")),
        Ok(&Answer {
            text: "Question: late\nLate answer.".into(),
            model: None,
        }),
    );
    assert!(
        cards
            .updates()
            .iter()
            .all(|update| update.generation != old_generation
                || update
                    .card
                    .as_ref()
                    .is_none_or(|card| !matches!(card.status, CardStatus::Complete { .. }))),
        "a late completion after Close is rejected"
    );
    assert!(controller.inner.lock().card.is_none());

    entries.push(mic(2_000, 3_000, "let me take a look at new"));
    assert!(controller.observe(
        "m",
        &entries,
        &meta,
        t0 + TRIGGER_COOLDOWN + Duration::from_secs(1)
    ));
    let new_generation = controller.generation();
    assert!(new_generation > closed_generation);
    controller.inner.finish(
        &RequestIdentity {
            generation: old_generation,
            meeting_id: "m".into(),
        },
        Some(&session("ses_test")),
        Ok(&Answer {
            text: "Question: stale\nStale answer.".into(),
            model: None,
        }),
    );
    let latest = cards.updates().last().cloned().expect("working update");
    assert_eq!(latest.generation, new_generation);
    assert!(matches!(
        latest.card.as_ref().map(|card| &card.status),
        Some(CardStatus::Working { .. })
    ));
    assert!(matches!(
        controller
            .inner
            .lock()
            .card
            .as_ref()
            .map(|card| &card.status),
        Some(CardStatus::Working { .. })
    ));
    // New trigger's own completion still lands on the right generation.
    controller.inner.finish(
        &RequestIdentity {
            generation: new_generation,
            meeting_id: "m".into(),
        },
        Some(&session("ses_test")),
        Ok(&Answer {
            text: "Question: fresh\nFresh answer.".into(),
            model: None,
        }),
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
        .expect("new completion");
    assert_eq!(completed.unwrap().question.as_deref(), Some("at new"));
}

#[test]
fn detector_cooldown_keys_the_normalized_phrase_ignoring_trailing_question() {
    let mut detector = Detector::new();
    let t0 = Instant::now();
    let seed = vec![mic(0, 1_000, "prime")];
    assert_eq!(detector.observe(&seed, DEFAULT_PHRASE, t0), None);

    let mut entries = vec![
        mic(0, 1_000, "prime"),
        mic(
            1_000,
            2_000,
            "so um let me take a look at the billing decision",
        ),
    ];
    let trigger = detector
        .observe(&entries, DEFAULT_PHRASE, t0 + Duration::from_millis(100))
        .expect("first trigger");
    assert_eq!(trigger.question.as_deref(), Some("at the billing decision"));

    // Different surrounding words and punctuation but the same normalized
    // phrase are the repeated recognition the cooldown holds.
    entries.push(mic(
        2_000,
        3_000,
        "Okay, let me take a look at the billing decision.",
    ));
    assert_eq!(
        detector.observe(&entries, DEFAULT_PHRASE, t0 + Duration::from_secs(1)),
        None
    );

    // Revised or different trailing words within the cooldown do not refire.
    entries.push(mic(3_000, 4_000, "let me take a look at the launch date"));
    assert_eq!(
        detector.observe(&entries, DEFAULT_PHRASE, t0 + Duration::from_secs(2)),
        None
    );

    // After the cooldown the next phrase occurrence triggers again.
    entries.push(mic(4_000, 5_000, "let me take a look at the launch date"));
    let trigger = detector
        .observe(
            &entries,
            DEFAULT_PHRASE,
            t0 + TRIGGER_COOLDOWN + Duration::from_secs(1),
        )
        .expect("a later utterance triggers");
    assert_eq!(trigger.question.as_deref(), Some("at the launch date"));
}

#[test]
fn cancel_all_until_bounds_the_wait_on_a_stalled_interrupt() {
    let _lab = LabGuard::enable();
    let cards = Cards::default();
    let sink = cards.clone();
    let gate = Arc::new(Gate::default());
    let agent = Arc::new(
        FakeAgent::default()
            .with_interrupt_gate(gate.clone())
            .with_asks([Ask::WaitCancel]),
    );
    let controller = Controller::new(agent.clone(), Arc::new(move |update| sink.push(update)));
    let meta = metadata();
    let t0 = Instant::now();
    let entries = vec![mic(0, 1_000, "let me take a look at first")];
    controller.prime("m", &[]);
    assert!(controller.observe("m", &entries, &meta, t0));
    wait_until(|| !agent.asks().is_empty());

    let started = Instant::now();
    cancel_all_until(Instant::now() + Duration::from_millis(80));
    let elapsed = started.elapsed();
    assert!(
        elapsed < Duration::from_secs(1),
        "cancel_all_until waited past its deadline: {elapsed:?}"
    );
    assert!(
        gate.wait_entered(),
        "the stalled interrupt attempt still started"
    );
    gate.release();
    wait_until(|| agent.interrupted().contains(&"ses_test".to_owned()));
}
