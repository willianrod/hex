use std::time::{Duration, Instant};

use super::super::*;
use super::support::*;

#[test]
fn detector_reads_only_new_microphone_text_and_honors_cooldown() {
    let mut detector = Detector::new();
    let t0 = Instant::now();
    let initial = vec![
        system(0, 1_000, "let me take a look at the plan"),
        mic(1_000, 2_000, "let me take a look at the billing decision"),
    ];
    // First observation seeds the cursor: existing speech never triggers.
    assert_eq!(detector.observe(&initial, DEFAULT_PHRASE, t0), None);

    let mut entries = initial.clone();
    entries.push(system(2_000, 3_000, "let me take a look remotely"));
    assert_eq!(detector.observe(&entries, DEFAULT_PHRASE, t0), None);

    entries.push(mic(3_000, 4_000, "let me take a look at renewals"));
    let trigger = detector
        .observe(&entries, DEFAULT_PHRASE, t0)
        .expect("microphone phrase triggers");
    assert_eq!(trigger.question.as_deref(), Some("at renewals"));

    // The same entries are never replayed as new.
    assert_eq!(detector.observe(&entries, DEFAULT_PHRASE, t0), None);

    entries.push(mic(4_000, 5_000, "Let me take a look."));
    assert_eq!(
        detector.observe(&entries, DEFAULT_PHRASE, t0 + Duration::from_secs(1)),
        None,
        "the same phrase repeated with revised trailing words is held by the cooldown"
    );
    entries.push(mic(5_000, 6_000, "LET ME TAKE A LOOK at pricing!"));
    assert_eq!(
        detector.observe(&entries, DEFAULT_PHRASE, t0 + Duration::from_secs(2)),
        None,
        "a repeated recognition of the same utterance with an extra trailing word is held"
    );
    entries.push(mic(6_000, 7_000, "let me take a look"));
    assert_eq!(
        detector
            .observe(
                &entries,
                DEFAULT_PHRASE,
                t0 + TRIGGER_COOLDOWN + Duration::from_secs(2),
            )
            .map(|trigger| trigger.question),
        Some(None)
    );

    // A primed attach ignores everything already in the transcript.
    let mut primed = Detector::new();
    primed.prime(&entries);
    assert_eq!(primed.observe(&entries, DEFAULT_PHRASE, t0), None);
}

#[test]
fn cooldown_ignores_revised_trailing_question_tokens() {
    let mut detector = Detector::new();
    let t0 = Instant::now();
    let seed = vec![mic(0, 1_000, "prime")];
    assert_eq!(detector.observe(&seed, DEFAULT_PHRASE, t0), None);

    let mut entries = vec![mic(1_000, 2_000, "let me take a look at pricing")];
    assert_eq!(
        detector
            .observe(&entries, DEFAULT_PHRASE, t0)
            .and_then(|trigger| trigger.question),
        Some("at pricing".into())
    );
    entries.push(mic(
        2_000,
        3_000,
        "let me take a look at pricing and billing",
    ));
    assert_eq!(
        detector.observe(&entries, DEFAULT_PHRASE, t0 + Duration::from_secs(1)),
        None,
        "revised trailing tokens within the cooldown do not refire"
    );
    entries.push(mic(3_000, 4_000, "let me take a look"));
    assert_eq!(
        detector.observe(&entries, DEFAULT_PHRASE, t0 + Duration::from_secs(2)),
        None,
        "the normalized phrase shares one cooldown key"
    );
    entries.push(mic(4_000, 5_000, "let me take a look at billing"));
    let trigger = detector
        .observe(
            &entries,
            DEFAULT_PHRASE,
            t0 + TRIGGER_COOLDOWN + Duration::from_secs(1),
        )
        .expect("a later utterance triggers after the cooldown");
    assert_eq!(trigger.question.as_deref(), Some("at billing"));
}

#[test]
fn detector_extension_does_not_retrigger_and_detects_a_spanning_phrase() {
    let mut detector = Detector::new();
    let t0 = Instant::now();
    let initial = vec![mic(0, 1_000, "hello let me take a")];
    assert_eq!(detector.observe(&initial, DEFAULT_PHRASE, t0), None);

    let extended = vec![mic(0, 2_000, "hello let me take a look at pricing")];
    let trigger = detector
        .observe(&extended, DEFAULT_PHRASE, t0 + Duration::from_millis(100))
        .expect("a phrase spanning the extension triggers");
    assert_eq!(trigger.question.as_deref(), Some("at pricing"));

    // Extending or revising the tail after the phrase was consumed never
    // rescans and retriggers it, even well past the cooldown.
    let revised = vec![mic(
        0,
        3_000,
        "hello let me take a look at pricing and billing",
    )];
    assert_eq!(
        detector.observe(
            &revised,
            DEFAULT_PHRASE,
            t0 + TRIGGER_COOLDOWN + Duration::from_secs(5),
        ),
        None
    );
    let prefixed = vec![mic(
        0,
        3_000,
        "well hello let me take a look at pricing and billing",
    )];
    assert_eq!(
        detector.observe(
            &prefixed,
            DEFAULT_PHRASE,
            t0 + TRIGGER_COOLDOWN + Duration::from_secs(6),
        ),
        None
    );
}

#[test]
fn detector_returns_the_newest_trigger_in_one_poll_batch_without_dropping_or_replaying() {
    let mut detector = Detector::new();
    let t0 = Instant::now();
    let seed = vec![mic(0, 1_000, "prime")];
    assert_eq!(detector.observe(&seed, DEFAULT_PHRASE, t0), None);

    let entries = vec![
        mic(0, 1_000, "prime"),
        mic(1_000, 2_000, "let me take a look at first"),
        mic(2_000, 3_000, "let me take a look at second"),
    ];
    let trigger = detector
        .observe(&entries, DEFAULT_PHRASE, t0 + Duration::from_secs(1))
        .expect("both fresh entries are evaluated; newest wins");
    assert_eq!(trigger.question.as_deref(), Some("at second"));
    assert_eq!(
        detector.observe(
            &entries,
            DEFAULT_PHRASE,
            t0 + TRIGGER_COOLDOWN + Duration::from_secs(2)
        ),
        None,
        "neither entry in the batch is replayed later"
    );

    let mut detector = Detector::new();
    assert_eq!(detector.observe(&seed, DEFAULT_PHRASE, t0), None);
    let entries = vec![
        mic(0, 1_000, "prime"),
        mic(
            1_000,
            2_000,
            "let me take a look at pricing, then let me take a look at billing",
        ),
    ];
    let trigger = detector
        .observe(&entries, DEFAULT_PHRASE, t0 + Duration::from_secs(1))
        .expect("the newest phrase occurrence in the same entry wins");
    assert_eq!(trigger.question.as_deref(), Some("at billing"));
    assert_eq!(
        detector.observe(
            &entries,
            DEFAULT_PHRASE,
            t0 + TRIGGER_COOLDOWN + Duration::from_secs(2)
        ),
        None,
        "the batch's multiple occurrences are all consumed"
    );
}

#[test]
fn configured_phrase_matches_word_aligned_and_invalid_falls_back() {
    let t0 = Instant::now();
    let mut detector = Detector::new();
    let seed = vec![mic(0, 1_000, "prime")];
    assert_eq!(detector.observe(&seed, "check the docs", t0), None);

    let mut entries = vec![
        mic(0, 1_000, "prime"),
        mic(2_000, 3_000, "Check, the docs! At billing"),
    ];
    let trigger = detector
        .observe(&entries, "check the docs", t0 + Duration::from_secs(1))
        .expect("the saved phrase matches case and punctuation insensitively");
    assert_eq!(trigger.question.as_deref(), Some("At billing"));

    entries.push(mic(3_000, 4_000, "recheck the docs at shipping"));
    assert_eq!(
        detector.observe(&entries, "check the docs", t0 + Duration::from_secs(5)),
        None,
        "partial and embedded words never match"
    );
    entries.push(mic(4_000, 5_000, "the docs say check the docs at renewal"));
    let trigger = detector
        .observe(&entries, "check the docs", t0 + Duration::from_secs(6))
        .expect("whole words match");
    assert_eq!(trigger.question.as_deref(), Some("at renewal"));

    // An empty or invalid phrase falls back to the default instead of
    // turning matching off.
    let mut fallback = Detector::new();
    assert_eq!(fallback.observe(&seed, "", t0), None);
    let entries = vec![
        mic(0, 1_000, "prime"),
        mic(2_000, 3_000, "Let me take a look at the plan"),
    ];
    let trigger = fallback
        .observe(&entries, "nope", t0 + Duration::from_secs(1))
        .expect("invalid saved phrase uses the default");
    assert_eq!(trigger.question.as_deref(), Some("at the plan"));
}

#[test]
fn changing_the_saved_phrase_does_not_replay_old_speech() {
    let t0 = Instant::now();
    let mut detector = Detector::new();
    let seed = vec![mic(0, 1_000, "prime")];
    assert_eq!(detector.observe(&seed, "let me take a look", t0), None);
    let old = vec![
        mic(0, 1_000, "prime"),
        mic(1_000, 2_000, "check the docs at billing"),
    ];
    assert_eq!(
        detector.observe(&old, "let me take a look", t0 + Duration::from_secs(1)),
        None,
        "the old phrase does not match"
    );
    // Changing the phrase baselines the lines already heard: the matching old
    // line is not replayed with the new words.
    assert_eq!(
        detector.observe(&old, "check the docs", t0 + Duration::from_secs(2)),
        None
    );
    let mut fresh = old.clone();
    fresh.push(mic(2_000, 3_000, "check the docs at renewal"));
    let trigger = detector
        .observe(&fresh, "check the docs", t0 + Duration::from_secs(3))
        .expect("new speech after the phrase edit triggers");
    assert_eq!(trigger.question.as_deref(), Some("at renewal"));
}

#[test]
fn controller_takes_the_newest_trigger_from_one_batch() {
    let _lab = LabGuard::enable();
    let cards = Cards::default();
    let sink = cards.clone();
    let agent =
        Arc::new(FakeAgent::default().with_asks([Ask::Reply("Question: second\nSecond answer.")]));
    let controller = Controller::new(agent.clone(), Arc::new(move |card| sink.push(card)));
    let meta = metadata();
    let t0 = Instant::now();
    controller.prime("m", &[]);
    let entries = vec![
        mic(1_000, 2_000, "let me take a look at first"),
        mic(2_000, 3_000, "let me take a look at second"),
    ];
    assert!(controller.observe("m", &entries, &meta, t0));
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
        .expect("newest trigger in the batch answers");
    assert_eq!(completed.unwrap().question.as_deref(), Some("at second"));
    assert_eq!(agent.asks().len(), 1);
}
