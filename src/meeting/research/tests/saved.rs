use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use super::super::*;
use super::support::*;

fn saver(calls: Arc<Mutex<Vec<(String, SavedResearch)>>>) -> Saver {
    Arc::new(move |meeting_id, entry| {
        calls.lock().unwrap().push((meeting_id.to_owned(), entry));
        Ok(())
    })
}

fn completed(reply: &'static str, model: Option<ModelRef>, saver: Saver) -> (Controller, Cards) {
    let cards = Cards::default();
    let sink = cards.clone();
    let agent = Arc::new(
        FakeAgent::default()
            .with_asks([Ask::Reply(reply)])
            .with_answer_model(model),
    );
    let controller = Controller::with_saver(agent, Arc::new(move |card| sink.push(card)), saver);
    let meta = metadata();
    let entries = vec![mic(0, 1_000, "let me take a look")];
    controller.prime("m", &[]);
    controller.observe("m", &entries, &meta, Instant::now());
    cards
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
    (controller, cards)
}

#[test]
fn saving_a_completed_card_records_every_field_and_flips_to_saved_once() {
    let _lab = LabGuard::enable();
    let calls = Arc::new(Mutex::new(Vec::new()));
    let model = ModelRef {
        provider: "anthropic".into(),
        id: "claude-sonnet-4-5".into(),
    };
    let cards = Cards::default();
    let sink = cards.clone();
    let agent = Arc::new(
        FakeAgent::default()
            .with_asks([Ask::Reply(
                "Question: Where is the launch plan?\nThe launch plan is in Confluence.\n\nSources:\n- Confluence: Launch plan — https://example.com/launch",
            )])
            .with_answer_model(Some(model)),
    );
    let controller = Controller::with_saver(
        agent,
        Arc::new(move |card| sink.push(card)),
        saver(Arc::clone(&calls)),
    );
    let meta = metadata();
    let entries = vec![mic(0, 1_000, "let me take a look")];
    controller.prime("m", &[]);
    controller.observe("m", &entries, &meta, Instant::now());
    let card = cards
        .wait_for(Duration::from_secs(2), |card| {
            matches!(
                card,
                Some(Card {
                    status: CardStatus::Complete { .. },
                    ..
                })
            )
        })
        .expect("completed card")
        .unwrap();
    assert_eq!(card.save, SaveState::Ready);
    assert!(card.can_save());

    assert_eq!(controller.save(), Ok(()));
    let saved = cards
        .wait_for(Duration::from_secs(2), |card| {
            matches!(
                card,
                Some(Card {
                    save: SaveState::Saved,
                    ..
                })
            )
        })
        .expect("saved card");
    assert!(
        matches!(
            &saved.unwrap().status,
            CardStatus::Complete { answer, .. } if answer == "The launch plan is in Confluence."
        ),
        "the card stays readable after saving"
    );
    assert_eq!(
        cards
            .all()
            .iter()
            .filter(|card| matches!(
                card,
                Some(Card {
                    save: SaveState::Saved,
                    ..
                })
            ))
            .count(),
        1,
        "saved is announced once"
    );
    let recorded = calls.lock().unwrap().clone();
    assert_eq!(recorded.len(), 1);
    let (meeting_id, entry) = &recorded[0];
    assert_eq!(meeting_id, "m");
    assert_eq!(entry.question.as_deref(), Some("Where is the launch plan?"));
    assert_eq!(entry.answer, "The launch plan is in Confluence.");
    assert_eq!(entry.sources.len(), 1);
    assert_eq!(entry.sources[0].service, "Confluence");
    assert_eq!(entry.sources[0].title, "Launch plan");
    assert_eq!(
        entry.sources[0].link.as_deref(),
        Some("https://example.com/launch")
    );
    assert_eq!(entry.model.as_deref(), Some("anthropic/claude-sonnet-4-5"));
    assert_eq!(entry.session_id, "ses_test");
    assert!(entry.created_at_ms > 0);

    assert_eq!(controller.save(), Ok(()));
    assert_eq!(
        calls.lock().unwrap().len(),
        1,
        "a saved card is not saved twice"
    );
}

#[test]
fn a_failed_save_stays_unsaved_shows_failure_and_can_be_retried() {
    let _lab = LabGuard::enable();
    let cards = Cards::default();
    let sink = cards.clone();
    let attempts = Arc::new(Mutex::new(0usize));
    let attempts_saver = Arc::clone(&attempts);
    let saver: Saver = Arc::new(move |_, _| {
        let mut attempts = attempts_saver.lock().unwrap();
        *attempts += 1;
        if *attempts == 1 {
            Err(SaveError::Failed)
        } else {
            Ok(())
        }
    });
    let agent = Arc::new(
        FakeAgent::default().with_asks([Ask::Reply("Question: What next?\nShip the fix.")]),
    );
    let controller = Controller::with_saver(agent, Arc::new(move |card| sink.push(card)), saver);
    let meta = metadata();
    let entries = vec![mic(0, 1_000, "let me take a look")];
    controller.prime("m", &[]);
    controller.observe("m", &entries, &meta, Instant::now());
    cards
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

    assert_eq!(controller.save(), Err(SaveError::Failed));
    let failed = cards
        .wait_for(Duration::from_secs(2), |card| {
            matches!(
                card,
                Some(Card {
                    save: SaveState::Failed,
                    ..
                })
            )
        })
        .expect("failed save state")
        .unwrap();
    assert!(failed.can_save(), "a failed save can be retried");
    assert!(failed.is_complete());
    assert_eq!(*attempts.lock().unwrap(), 1);

    assert_eq!(controller.save(), Ok(()));
    cards
        .wait_for(Duration::from_secs(2), |card| {
            matches!(
                card,
                Some(Card {
                    save: SaveState::Saved,
                    ..
                })
            )
        })
        .expect("saved after retry");
    assert_eq!(*attempts.lock().unwrap(), 2);
}

#[test]
fn save_requires_a_completed_answer_and_the_lab_gate() {
    let calls = Arc::new(Mutex::new(Vec::new()));
    let cards = Cards::default();
    let sink = cards.clone();
    let lab = LabGuard::enable();
    let controller = Controller::with_saver(
        Arc::new(FakeAgent::default()),
        Arc::new(move |card| sink.push(card)),
        saver(Arc::clone(&calls)),
    );
    assert_eq!(controller.save(), Err(SaveError::Unavailable));
    assert!(calls.lock().unwrap().is_empty());

    // A failed request's card is not a completed answer.
    let failed_cards = Cards::default();
    let sink = failed_cards.clone();
    let agent = Arc::new(FakeAgent::default().with_asks([Ask::Fail(Failure::EmptyAnswer)]));
    let failed_controller = Controller::with_saver(
        agent,
        Arc::new(move |card| sink.push(card)),
        saver(Arc::clone(&calls)),
    );
    let meta = metadata();
    let entries = vec![mic(0, 1_000, "let me take a look")];
    failed_controller.prime("m", &[]);
    failed_controller.observe("m", &entries, &meta, Instant::now());
    failed_cards
        .wait_for(Duration::from_secs(2), |card| {
            matches!(
                card,
                Some(Card {
                    status: CardStatus::Failed(_),
                    ..
                })
            )
        })
        .expect("failed card");
    assert_eq!(failed_controller.save(), Err(SaveError::Incomplete));
    assert!(calls.lock().unwrap().is_empty());

    // Complete one card, then turn the lab off before saving.
    let (controller, _cards) = completed(
        "Question: What next?\nShip it.",
        None,
        saver(Arc::clone(&calls)),
    );
    drop(lab);
    assert_eq!(controller.save(), Err(SaveError::Disabled));
    assert!(
        calls.lock().unwrap().is_empty(),
        "nothing is written while the lab is off"
    );
}

#[test]
fn an_early_save_refusal_marks_the_card_failed_and_can_be_retried() {
    let _lab = LabGuard::enable();
    let calls = Arc::new(Mutex::new(Vec::new()));
    let (controller, cards) = completed(
        "Question: What next?\nShip it.",
        None,
        saver(Arc::clone(&calls)),
    );
    let session = controller.inner.lock().session.take();
    assert!(session.is_some());
    assert_eq!(controller.save(), Err(SaveError::Unavailable));
    let failed = cards
        .wait_for(Duration::from_secs(2), |card| {
            matches!(
                card,
                Some(Card {
                    save: SaveState::Failed,
                    status: CardStatus::Complete { .. },
                    ..
                })
            )
        })
        .expect("early refusal shows failure on the completed card")
        .unwrap();
    assert!(failed.can_save(), "the refused save stays retryable");
    assert!(
        calls.lock().unwrap().is_empty(),
        "no saver runs for an early refusal"
    );

    controller.inner.lock().session = session;
    assert_eq!(controller.save(), Ok(()));
    cards
        .wait_for(Duration::from_secs(2), |card| {
            matches!(
                card,
                Some(Card {
                    save: SaveState::Saved,
                    ..
                })
            )
        })
        .expect("retry after restoring the session saves");
    assert_eq!(calls.lock().unwrap().len(), 1);
}

#[test]
fn a_worker_spawn_failure_can_be_surfaced_and_retried() {
    let _lab = LabGuard::enable();
    let calls = Arc::new(Mutex::new(Vec::new()));
    let (controller, cards) = completed(
        "Question: What next?\nShip it.",
        None,
        saver(Arc::clone(&calls)),
    );
    assert!(controller.fail_save());
    let failed = cards
        .wait_for(Duration::from_secs(2), |card| {
            matches!(
                card,
                Some(Card {
                    save: SaveState::Failed,
                    status: CardStatus::Complete { .. },
                    ..
                })
            )
        })
        .expect("spawn failure shows failure on the card")
        .unwrap();
    assert!(failed.can_save());
    assert!(
        !controller.fail_save(),
        "an already failed card is not re-announced"
    );

    assert_eq!(controller.save(), Ok(()));
    cards
        .wait_for(Duration::from_secs(2), |card| {
            matches!(
                card,
                Some(Card {
                    save: SaveState::Saved,
                    ..
                })
            )
        })
        .expect("retrying Save succeeds");
    assert_eq!(calls.lock().unwrap().len(), 1);
}

#[test]
fn a_delayed_earlier_save_keeps_trigger_order_in_the_manifest() {
    let _lab = LabGuard::enable();
    let root = std::env::temp_dir().join(format!(
        "hex-research-save-order-{}-{}",
        std::process::id(),
        crate::desktop::events::now_ms()
    ));
    let id = format!(
        "ordered-{}-{}",
        std::process::id(),
        crate::desktop::events::now_ms()
    );
    let directory = root.join(&id);
    std::fs::create_dir_all(&directory).unwrap();
    let manifest = crate::meeting::test_manifest(
        &id,
        "Order sync",
        crate::meeting::MeetingStatus::Recording,
        crate::desktop::events::now_ms(),
    );
    crate::meeting::write_manifest(&directory, &manifest).unwrap();

    let first_gate = Arc::new(Gate::default());
    let gate_for_saver = Arc::clone(&first_gate);
    let root_for_saver = root.clone();
    let calls = Arc::new(Mutex::new(0usize));
    let calls_for_saver = Arc::clone(&calls);
    let saver: Saver = Arc::new(move |meeting_id, entry| {
        let attempt = {
            let mut calls = calls_for_saver.lock().unwrap();
            *calls += 1;
            *calls
        };
        if attempt == 1 {
            gate_for_saver.enter_and_wait();
        }
        save_research_in(&root_for_saver, meeting_id, entry)
    });

    let cards = Cards::default();
    let sink = cards.clone();
    let agent = Arc::new(FakeAgent::default().with_asks([
        Ask::Reply("Question: First?\nFirst answer."),
        Ask::Reply("Question: Second?\nSecond answer."),
    ]));
    let controller = Controller::with_saver(agent, Arc::new(move |card| sink.push(card)), saver);
    let meta = metadata();
    let t0 = Instant::now();
    let mut entries = vec![mic(0, 1_000, "let me take a look")];
    controller.prime(&id, &[]);
    assert!(controller.observe(&id, &entries, &meta, t0));
    cards
        .wait_for(Duration::from_secs(2), |card| {
            matches!(
                card,
                Some(Card {
                    status: CardStatus::Complete { answer, .. },
                    ..
                }) if answer == "First answer."
            )
        })
        .expect("first answer");

    let saving = controller.clone();
    let first_save = std::thread::spawn(move || saving.save());
    assert!(
        first_gate.wait_entered(),
        "first save reached its manifest write"
    );

    entries.push(mic(2_000, 3_000, "let me take a look at second"));
    assert!(controller.observe(
        &id,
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
        .expect("second answer");
    assert_eq!(controller.save(), Ok(()), "the second save lands first");
    let stored = crate::meeting::read_manifest(&directory).unwrap();
    assert_eq!(
        stored
            .saved_research
            .iter()
            .map(|entry| entry.answer.as_str())
            .collect::<Vec<_>>(),
        vec!["Second answer."],
        "the later trigger saved while the earlier one was delayed"
    );

    first_gate.release();
    assert_eq!(first_save.join().unwrap(), Ok(()));
    let stored = crate::meeting::read_manifest(&directory).unwrap();
    assert_eq!(
        stored
            .saved_research
            .iter()
            .map(|entry| entry.answer.as_str())
            .collect::<Vec<_>>(),
        vec!["First answer.", "Second answer."],
        "the delayed earlier save lands before the later trigger"
    );
    assert!(
        stored.saved_research[0].created_at_ms < stored.saved_research[1].created_at_ms,
        "trigger timestamps are strictly ordered"
    );
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_stale_save_completion_never_marks_a_dismissed_card_saved() {
    let _lab = LabGuard::enable();
    let cards = Cards::default();
    let sink = cards.clone();
    let gate = Arc::new(Gate::default());
    let saver_gate = Arc::clone(&gate);
    let saver: Saver = Arc::new(move |_, _| {
        saver_gate.enter_and_wait();
        Ok(())
    });
    let agent =
        Arc::new(FakeAgent::default().with_asks([Ask::Reply("Question: What next?\nShip it.")]));
    let controller = Controller::with_saver(agent, Arc::new(move |card| sink.push(card)), saver);
    let meta = metadata();
    let entries = vec![mic(0, 1_000, "let me take a look")];
    controller.prime("m", &[]);
    controller.observe("m", &entries, &meta, Instant::now());
    cards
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

    let saving = controller.clone();
    let handle = std::thread::spawn(move || saving.save());
    assert!(gate.wait_entered(), "saver started");
    controller.dismiss();
    gate.release();
    assert_eq!(handle.join().unwrap(), Ok(()));
    assert!(
        cards.all().iter().all(|card| !matches!(
            card,
            Some(Card {
                save: SaveState::Saved,
                ..
            })
        )),
        "a dismissed card never flips to Saved"
    );
}
