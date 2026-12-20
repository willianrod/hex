use std::time::{Duration, Instant};

use super::super::*;
use super::support::*;

#[test]
fn streamed_progress_and_answer_snapshots_settle_into_complete_sources() {
    let _lab = LabGuard::enable();
    let cards = Cards::default();
    let sink = cards.clone();
    let agent = Arc::new(FakeAgent::default().with_asks([Ask::Stream {
        updates: vec![
            AgentUpdate::Progress(Progress::ReadingWorkspace),
            AgentUpdate::Progress(Progress::SearchingWeb),
            AgentUpdate::Answer("Question: What did we decide?\nWe chose".into()),
            AgentUpdate::Answer("Question: What did we decide?\nWe chose the annual plan.".into()),
        ],
        result: Ok(
            "Question: What did we decide?\nWe chose the annual plan.\n\nSources:\n\
                 - Confluence: Launch plan — https://example.com/launch\n\
                 - Workspace: docs/plan.md",
        ),
    }]));
    let controller = Controller::new(agent, Arc::new(move |card| sink.push(card)));
    let meta = metadata();
    controller.prime("m", &[]);
    let entries = vec![mic(0, 1_000, "let me take a look")];
    assert!(controller.observe("m", &entries, &meta, Instant::now()));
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
        .expect("completed answer")
        .unwrap();
    assert_eq!(completed.question.as_deref(), Some("What did we decide?"));
    assert_eq!(
        completed.status,
        CardStatus::Complete {
            answer: "We chose the annual plan.".into(),
            model: None,
            sources: vec![
                ResearchSource {
                    service: "Confluence".into(),
                    title: "Launch plan".into(),
                    link: Some("https://example.com/launch".into()),
                },
                ResearchSource {
                    service: "Workspace".into(),
                    title: "docs/plan.md".into(),
                    link: None,
                },
            ],
        }
    );
    assert_eq!(
        completed.copy_text().unwrap(),
        "Question: What did we decide?\n\n\
         We chose the annual plan.\n\n\
         Sources:\n\
         - Confluence: Launch plan — https://example.com/launch\n\
         - Workspace: docs/plan.md"
    );

    let updates = cards.all();
    assert!(updates.iter().any(|card| matches!(
        card,
        Some(Card {
            status: CardStatus::Working {
                progress: Progress::ReadingWorkspace,
                ..
            },
            ..
        })
    )));
    assert!(updates.iter().any(|card| matches!(
        card,
        Some(Card {
            status: CardStatus::Working {
                progress: Progress::SearchingWeb,
                ..
            },
            ..
        })
    )));
    assert!(updates.iter().any(|card| matches!(
        card,
        Some(Card {
            status: CardStatus::Working { answer, .. },
            ..
        }) if answer == "We chose"
    )));
    assert!(updates.iter().any(|card| matches!(
        card,
        Some(Card {
            status: CardStatus::Working { answer, .. },
            ..
        }) if answer == "We chose the annual plan."
    )));
}

#[test]
fn copy_payload_requires_completion_and_omits_absent_parts() {
    let complete = Card {
        save: crate::meeting::research::SaveState::Ready,
        question: Some("What is next?".into()),
        status: CardStatus::Complete {
            answer: "Ship it.".into(),
            model: None,
            sources: vec![ResearchSource {
                service: "GitHub".into(),
                title: "Issue #1".into(),
                link: Some("https://example.com/1".into()),
            }],
        },
    };
    assert_eq!(
        complete.copy_text().as_deref(),
        Some(
            "Question: What is next?\n\nShip it.\n\nSources:\n- GitHub: Issue #1 — https://example.com/1"
        )
    );
    let answer_only = Card {
        save: crate::meeting::research::SaveState::Ready,
        question: None,
        status: CardStatus::Complete {
            answer: "Just the answer.".into(),
            model: None,
            sources: Vec::new(),
        },
    };
    assert_eq!(answer_only.copy_text().as_deref(), Some("Just the answer."));
    for status in [
        CardStatus::Working {
            progress: Progress::SearchingWeb,
            answer: "partial".into(),
        },
        CardStatus::Failed(Failure::TimedOut),
    ] {
        assert_eq!(
            Card {
                save: crate::meeting::research::SaveState::Ready,
                question: Some("Question?".into()),
                status,
            }
            .copy_text(),
            None
        );
    }
}

#[test]
fn superseding_mid_stream_replaces_the_partial_card_and_rejects_late_chunks() {
    let _lab = LabGuard::enable();
    let cards = Cards::default();
    let sink = cards.clone();
    let agent = Arc::new(FakeAgent::default().with_asks([
        Ask::StreamWaitCancel {
            updates: vec![
                AgentUpdate::Progress(Progress::ReadingWorkspace),
                AgentUpdate::Answer("Question: First?\nPartial first".into()),
            ],
        },
        Ask::Stream {
            updates: vec![AgentUpdate::Answer(
                "Question: Second?\nSecond answer.".into(),
            )],
            result: Ok("Question: Second?\nSecond answer."),
        },
    ]));
    let controller = Controller::new(agent.clone(), Arc::new(move |card| sink.push(card)));
    let meta = metadata();
    let t0 = Instant::now();
    controller.prime("m", &[]);
    let mut entries = vec![mic(0, 1_000, "let me take a look at first")];
    assert!(controller.observe("m", &entries, &meta, t0));
    let partial = cards
        .wait_for(Duration::from_secs(2), |card| {
            matches!(
                card,
                Some(Card {
                    status: CardStatus::Working { answer, .. },
                    ..
                }) if answer == "Partial first"
            )
        })
        .expect("partial first answer");
    assert_eq!(partial.unwrap().question.as_deref(), Some("at first"));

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
        .expect("second answer");
    assert_eq!(completed.unwrap().question.as_deref(), Some("at second"));
    assert_eq!(agent.interrupted(), vec!["ses_test".to_owned()]);
}

#[test]
fn terminal_cancellation_and_failure_after_partial_streaming_clear_or_fail_cleanly() {
    for terminal in ["lab_off", "close", "stop", "quit"] {
        let lab = LabGuard::enable();
        let cards = Cards::default();
        let sink = cards.clone();
        let agent = Arc::new(FakeAgent::default().with_asks([Ask::StreamWaitCancel {
            updates: vec![
                AgentUpdate::Progress(Progress::ReadingWorkspace),
                AgentUpdate::Answer("Question: Partial?\nHalf written".into()),
            ],
        }]));
        let controller = Controller::new(agent, Arc::new(move |card| sink.push(card)));
        let meta = metadata();
        let t0 = Instant::now();
        controller.prime("m", &[]);
        let entries = vec![mic(0, 1_000, "let me take a look at partial")];
        assert!(controller.observe("m", &entries, &meta, t0));
        cards
            .wait_for(Duration::from_secs(2), |card| {
                matches!(
                    card,
                    Some(Card {
                        status: CardStatus::Working { answer, .. },
                        ..
                    }) if answer == "Half written"
                )
            })
            .expect("partial streaming card");
        match terminal {
            "lab_off" => {
                drop(lab);
                controller.lab_off();
            }
            "close" => {
                controller.dismiss();
            }
            "stop" => controller.inner.stop(),
            "quit" => {
                cancel_all();
            }
            _ => unreachable!(),
        }
        assert!(
            controller.inner.lock().card.is_none(),
            "{terminal}: streaming card clears"
        );
        let before = cards.all().len();
        let identity = RequestIdentity {
            generation: controller.generation(),
            meeting_id: "m".into(),
        };
        controller
            .inner
            .stream_update(&identity, AgentUpdate::Answer("Late".into()));
        assert_eq!(cards.all().len(), before, "{terminal}: late stream ignored");
    }

    let _lab = LabGuard::enable();
    let cards = Cards::default();
    let sink = cards.clone();
    let agent = Arc::new(FakeAgent::default().with_asks([Ask::Stream {
        updates: vec![
            AgentUpdate::Progress(Progress::ReadingWorkspace),
            AgentUpdate::Answer("Question: Late?\nPartial".into()),
        ],
        result: Err(Failure::TimedOut),
    }]));
    let controller = Controller::new(agent, Arc::new(move |card| sink.push(card)));
    let meta = metadata();
    controller.prime("m", &[]);
    let entries = vec![mic(0, 1_000, "let me take a look at timeout")];
    assert!(controller.observe("m", &entries, &meta, Instant::now()));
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
        .expect("timeout replaces partial stream with failure");
    assert_eq!(
        failed.unwrap().status,
        CardStatus::Failed(Failure::TimedOut)
    );
}

#[test]
fn streamed_interpreted_question_replaces_a_partial_snapshot_with_the_full_question() {
    let _lab = LabGuard::enable();
    let cards = Cards::default();
    let sink = cards.clone();
    let agent = Arc::new(FakeAgent::default().with_asks([Ask::Stream {
        updates: vec![
            AgentUpdate::Answer("Question: What did\nWe chose".into()),
            AgentUpdate::Answer("Question: What did we decide?\nWe chose the annual plan.".into()),
        ],
        result: Ok("Question: What did we decide?\nWe chose the annual plan."),
    }]));
    let controller = Controller::new(agent, Arc::new(move |card| sink.push(card)));
    let meta = metadata();
    controller.prime("m", &[]);
    let entries = vec![mic(0, 1_000, "let me take a look")];
    assert!(controller.observe("m", &entries, &meta, Instant::now()));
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
        .expect("completed answer")
        .unwrap();
    assert_eq!(completed.question.as_deref(), Some("What did we decide?"));
    let updates = cards.all();
    assert!(updates.iter().any(|card| matches!(
        card,
        Some(Card {
            question: Some(question),
            status: CardStatus::Working { answer, .. },
            save: _,
        }) if question == "What did" && answer == "We chose"
    )));
    assert!(
        updates.iter().any(|card| matches!(
            card,
            Some(Card {
                question: Some(question),
                status: CardStatus::Working { answer, .. },
                save: _,
            }) if question == "What did we decide?" && answer == "We chose the annual plan."
        )),
        "the second snapshot updates both the question and answer"
    );
    assert!(
        !updates.iter().any(|card| matches!(
            card,
            Some(Card {
                question: Some(question),
                status: CardStatus::Working { answer, .. },
                save: _,
            }) if question == "What did" && answer == "We chose the annual plan."
        )),
        "the first truncated question must not freeze the header"
    );
}
