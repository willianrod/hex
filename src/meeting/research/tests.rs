use std::collections::VecDeque;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use super::context::{self, CONTEXT_WINDOW_MS, FOCUS_WINDOW_MS, MAX_CONTEXT_CHARS};
use super::*;
use crate::meeting::{MeetingSource, TranscriptEntry};

fn entry(source: MeetingSource, start_ms: u64, end_ms: u64, text: &str) -> TranscriptEntry {
    TranscriptEntry {
        source,
        start_ms,
        end_ms,
        text: text.to_owned(),
        speaker: None,
    }
}

fn mic(start_ms: u64, end_ms: u64, text: &str) -> TranscriptEntry {
    entry(MeetingSource::Microphone, start_ms, end_ms, text)
}

fn system(start_ms: u64, end_ms: u64, text: &str) -> TranscriptEntry {
    entry(MeetingSource::System, start_ms, end_ms, text)
}

#[derive(Clone, Default)]
struct Cards {
    inner: Arc<(Mutex<Vec<CardUpdate>>, Condvar)>,
}

impl Cards {
    fn push(&self, update: CardUpdate) {
        let (lock, cvar) = &*self.inner;
        lock.lock().unwrap().push(update);
        cvar.notify_all();
    }

    fn all(&self) -> Vec<Option<Card>> {
        self.inner
            .0
            .lock()
            .unwrap()
            .iter()
            .map(|update| update.card.clone())
            .collect()
    }

    fn updates(&self) -> Vec<CardUpdate> {
        self.inner.0.lock().unwrap().clone()
    }

    fn wait_for(
        &self,
        timeout: Duration,
        mut ready: impl FnMut(&Option<Card>) -> bool,
    ) -> Option<Option<Card>> {
        let (lock, cvar) = &*self.inner;
        let started = Instant::now();
        let mut guard = lock.lock().unwrap();
        loop {
            if let Some(last) = guard.last().map(|update| &update.card)
                && ready(last)
            {
                return Some(last.clone());
            }
            let left = timeout.checked_sub(started.elapsed())?;
            let (next, result) = cvar.wait_timeout(guard, left).unwrap();
            guard = next;
            if result.timed_out()
                && guard
                    .last()
                    .map(|update| &update.card)
                    .is_none_or(|last| !ready(last))
            {
                return None;
            }
        }
    }
}

#[derive(Clone)]
enum Ask {
    Reply(&'static str),
    Fail(Failure),
    WaitCancel,
}

#[derive(Default)]
struct Gate {
    state: Mutex<(bool, bool)>,
    changed: Condvar,
}

impl Gate {
    fn enter_and_wait(&self) {
        let mut state = self.state.lock().unwrap();
        state.0 = true;
        self.changed.notify_all();
        while !state.1 {
            state = self.changed.wait(state).unwrap();
        }
    }

    fn wait_entered(&self) -> bool {
        let deadline = Instant::now() + Duration::from_secs(2);
        let mut state = self.state.lock().unwrap();
        while !state.0 {
            let left = deadline.checked_duration_since(Instant::now());
            let Some(left) = left else {
                return false;
            };
            let (next, timeout) = self.changed.wait_timeout(state, left).unwrap();
            state = next;
            if timeout.timed_out() && !state.0 {
                return false;
            }
        }
        true
    }

    fn release(&self) {
        let mut state = self.state.lock().unwrap();
        state.1 = true;
        self.changed.notify_all();
    }
}

#[derive(Default)]
struct FakeAgent {
    create_results: Mutex<VecDeque<Result<String, Failure>>>,
    behaviors: Mutex<VecDeque<Ask>>,
    created: Mutex<Vec<String>>,
    create_deadlines: Mutex<Vec<Deadline>>,
    ask_deadlines: Mutex<Vec<Deadline>>,
    asks: Mutex<Vec<(String, String)>>,
    interrupted: Mutex<Vec<String>>,
    events: Mutex<Vec<String>>,
    create_gate: Mutex<Option<Arc<Gate>>>,
    interrupt_gate: Mutex<Option<Arc<Gate>>>,
}

impl FakeAgent {
    fn with_creates(self, results: impl IntoIterator<Item = Result<String, Failure>>) -> Self {
        self.create_results.lock().unwrap().extend(results);
        self
    }

    fn with_asks(self, asks: impl IntoIterator<Item = Ask>) -> Self {
        self.behaviors.lock().unwrap().extend(asks);
        self
    }

    fn with_create_gate(self, gate: Arc<Gate>) -> Self {
        *self.create_gate.lock().unwrap() = Some(gate);
        self
    }

    fn with_interrupt_gate(self, gate: Arc<Gate>) -> Self {
        *self.interrupt_gate.lock().unwrap() = Some(gate);
        self
    }

    fn events(&self) -> Vec<String> {
        self.events.lock().unwrap().clone()
    }

    fn created(&self) -> Vec<String> {
        self.created.lock().unwrap().clone()
    }

    fn asks(&self) -> Vec<(String, String)> {
        self.asks.lock().unwrap().clone()
    }

    fn create_deadlines(&self) -> Vec<Deadline> {
        self.create_deadlines.lock().unwrap().clone()
    }

    fn ask_deadlines(&self) -> Vec<Deadline> {
        self.ask_deadlines.lock().unwrap().clone()
    }

    fn interrupted(&self) -> Vec<String> {
        self.interrupted.lock().unwrap().clone()
    }
}

impl Agent for FakeAgent {
    fn create_session(
        &self,
        title: &str,
        request: RequestContext<'_>,
    ) -> Result<SessionId, Failure> {
        self.created.lock().unwrap().push(title.to_owned());
        self.create_deadlines
            .lock()
            .unwrap()
            .push(request.deadline());
        if let Some(gate) = self.create_gate.lock().unwrap().take() {
            gate.enter_and_wait();
        }
        let id = self
            .create_results
            .lock()
            .unwrap()
            .pop_front()
            .unwrap_or_else(|| Ok("ses_test".into()));
        id.and_then(SessionId::parse)
    }

    fn ask(
        &self,
        session: &SessionId,
        prompt: &str,
        request: RequestContext<'_>,
    ) -> Result<String, Failure> {
        self.ask_deadlines.lock().unwrap().push(request.deadline());
        self.asks
            .lock()
            .unwrap()
            .push((session.as_str().to_owned(), prompt.to_owned()));
        self.events
            .lock()
            .unwrap()
            .push(format!("ask {}", session.as_str()));
        match self
            .behaviors
            .lock()
            .unwrap()
            .pop_front()
            .unwrap_or(Ask::Reply("Question: What is next?\nThe answer."))
        {
            Ask::Reply(reply) => Ok(reply.to_owned()),
            Ask::Fail(failure) => Err(failure),
            Ask::WaitCancel => {
                let started = Instant::now();
                while started.elapsed() < Duration::from_secs(3) {
                    if request.cancel().load(Ordering::Acquire) {
                        return Err(Failure::Cancelled);
                    }
                    std::thread::sleep(Duration::from_millis(5));
                }
                Ok("Question: late?\nlate".into())
            }
        }
    }

    fn interrupt(&self, session: &SessionId) {
        if let Some(gate) = self.interrupt_gate.lock().unwrap().take() {
            gate.enter_and_wait();
        }
        self.events
            .lock()
            .unwrap()
            .push(format!("interrupt {}", session.as_str()));
        self.interrupted
            .lock()
            .unwrap()
            .push(session.as_str().to_owned());
    }
}

fn session(id: &str) -> SessionId {
    SessionId::parse(id).unwrap()
}

fn wait_until(mut ready: impl FnMut() -> bool) {
    let started = Instant::now();
    while !ready() && started.elapsed() < Duration::from_secs(2) {
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(ready(), "condition not met before timeout");
}

fn metadata() -> MeetingMetadata {
    MeetingMetadata {
        title: "Design sync".into(),
        app: Some("Zoom".into()),
        calendar_title: Some("Weekly design sync".into()),
        attendees: vec!["Dana".into(), "River".into()],
        transcript_language: Some("en".into()),
        ..Default::default()
    }
}

#[test]
fn phrase_matches_word_aligned_and_takes_trailing_words_as_question() {
    assert_eq!(
        trigger_in_text(
            "Let me take a look, at the billing decision!",
            DEFAULT_PHRASE
        ),
        Some(Trigger {
            question: Some("at the billing decision!".into())
        })
    );
    assert_eq!(
        trigger_in_text("so let me take a look.", DEFAULT_PHRASE),
        Some(Trigger { question: None })
    );
    assert_eq!(
        trigger_in_text("Let me take a look", DEFAULT_PHRASE),
        Some(Trigger { question: None })
    );
    for text in [
        "let me take a looker at this",
        "let me take a",
        "let me look at this",
        "please take a look",
        "let me take a look-elsewhere",
        "",
    ] {
        assert_eq!(trigger_in_text(text, DEFAULT_PHRASE), None, "{text}");
    }
}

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
        detector
            .observe(&entries, DEFAULT_PHRASE, t0 + Duration::from_secs(1))
            .map(|trigger| trigger.question),
        Some(None),
        "a new utterance triggers"
    );
    entries.push(mic(5_000, 6_000, "LET ME TAKE A LOOK!"));
    assert_eq!(
        detector.observe(&entries, DEFAULT_PHRASE, t0 + Duration::from_secs(2)),
        None,
        "a repeated recognition of the same utterance is held by the cooldown"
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
    assert!(controller.observe("m", &entries, &meta, true, t0));
    let completed = cards
        .wait_for(Duration::from_secs(2), |card| {
            matches!(
                card,
                Some(Card {
                    status: CardStatus::Complete { answer },
                    ..
                }) if answer == "Second answer."
            )
        })
        .expect("newest trigger in the batch answers");
    assert_eq!(completed.unwrap().question.as_deref(), Some("at second"));
    assert_eq!(agent.asks().len(), 1);
}

#[test]
fn prompt_carries_metadata_bounded_transcript_focus_and_language() {
    let old_start = 1_000;
    let old_end = old_start + 500;
    let newest = old_start + CONTEXT_WINDOW_MS + 120_000;
    let mut entries = vec![mic(old_start, old_end, "very old discussion")];
    entries.push(system(
        newest - 20_000,
        newest - 19_000,
        "earlier context line",
    ));
    entries.push(mic(newest - 5_000, newest - 4_000, "the newest focus line"));
    let prompt = build_prompt(&metadata(), &entries, Some("What about pricing?"));
    for expected in [
        "Title: Design sync",
        "App: Zoom",
        "Calendar event: Weekly design sync",
        "Attendees: Dana, River",
        "Question from the user: What about pricing?",
        "Answer in the same language as the meeting transcript (en).",
        "Use only read-only local workspace tools and read-only web tools",
        "Never send messages",
        "Question: <the question you are answering>",
        "earlier context line",
        "[FOCUS]",
        "the newest focus line",
    ] {
        assert!(
            prompt.contains(expected),
            "missing {expected:?} in {prompt}"
        );
    }
    for absent in [
        "hex meetings search",
        "hex mcp",
        "connected tools",
        "Sources:",
        "very old discussion",
    ] {
        assert!(
            !prompt.contains(absent),
            "unexpected {absent:?} in {prompt}"
        );
    }
    assert!(
        prompt.contains("You: earlier context line")
            || prompt.contains("Them: earlier context line")
    );
    assert!(prompt.contains("You: the newest focus line"));

    // Without an explicit question, the agent is asked to infer it from focus.
    let inferred = build_prompt(&metadata(), &entries, None);
    assert!(inferred.contains("Identify the open question from the focus turns"));
    assert!(!inferred.contains("Question from the user:"));

    // The newest lines stay in place while the context stays within budget.
    let mut many = Vec::new();
    for index in 0..200u64 {
        many.push(mic(index * 1_000, index * 1_000 + 900, "filler words here"));
    }
    many.push(mic(200_000, 200_900, "latest important line"));
    let context = context::transcript_context(&many, &metadata());
    assert!(context.chars().count() <= MAX_CONTEXT_CHARS + 100);
    assert!(context.contains("latest important line"));
    assert!(context.lines().last().unwrap().contains("[FOCUS]"));

    let (question, answer) = context::parse_reply(
        "Question: What did we decide about pricing?\nWe chose the annual plan.",
    );
    assert_eq!(
        question.as_deref(),
        Some("What did we decide about pricing?")
    );
    assert_eq!(answer, "We chose the annual plan.");
    for raw in [
        "**Question:** What did we decide about pricing?\nWe chose the annual plan.",
        "**Question:** **What did we decide about pricing?**\nWe chose the annual plan.",
        "**Question**: \"What did we decide about pricing?\"\nWe chose the annual plan.",
        "### Question: What did we decide about pricing?\nWe chose the annual plan.",
        "> Question: What did we decide about pricing?\nWe chose the annual plan.",
    ] {
        assert_eq!(
            context::parse_reply(raw),
            (
                Some("What did we decide about pricing?".to_owned()),
                "We chose the annual plan.".to_owned()
            ),
            "{raw}"
        );
    }
    assert_eq!(
        context::parse_reply("No header here."),
        (None, "No header here.".to_owned())
    );
    assert_eq!(FOCUS_WINDOW_MS, 60_000);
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
    controller.observe("m", &entries, &meta, true, t0);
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
            question: Some("at the billing decision".into()),
            status: CardStatus::Complete {
                answer: "First answer.".into()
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
        true,
        t0 + TRIGGER_COOLDOWN + Duration::from_secs(1),
    );
    let completed = cards
        .wait_for(Duration::from_secs(2), |card| {
            matches!(
                card,
                Some(Card {
                    status: CardStatus::Complete { answer },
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
    assert!(!controller.observe("m", &entries, &meta, true, t0));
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
    assert!(controller.observe("m", &entries, &meta, true, t0));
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
        true,
        t0 + TRIGGER_COOLDOWN + Duration::from_secs(1)
    ));
    let completed = cards
        .wait_for(Duration::from_secs(2), |card| {
            matches!(
                card,
                Some(Card {
                    status: CardStatus::Complete { answer },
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
            status: CardStatus::Working
        }) if question == "at first"
    )));
    assert!(seen.iter().any(|card| matches!(
        card,
        Some(Card {
            question: Some(question),
            status: CardStatus::Working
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
        (Ask::Fail(Failure::Cancelled), Failure::Cancelled),
    ] {
        let cards = Cards::default();
        let sink = cards.clone();
        let agent = Arc::new(FakeAgent::default().with_asks([ask]));
        let controller = Controller::new(agent, Arc::new(move |card| sink.push(card)));
        let meta = metadata();
        let entries = vec![mic(0, 1_000, "let me take a look")];
        controller.prime("m", &[]);
        controller.observe("m", &entries, &meta, true, Instant::now());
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
    controller.observe("m", &entries, &meta, true, t0);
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
        true,
        t0 + TRIGGER_COOLDOWN + Duration::from_secs(1),
    );
    let completed = cards
        .wait_for(Duration::from_secs(2), |card| {
            matches!(
                card,
                Some(Card {
                    status: CardStatus::Complete { answer },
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
    let _lab = LabGuard::enable();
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
    assert!(!controller.observe("m", &entries, &meta, false, t0));
    assert!(agent.created().is_empty() && agent.asks().is_empty());
    assert!(cards.all().is_empty());

    // Turning the lab on baselines the lines already heard: no replay.
    assert!(!controller.observe("m", &entries, &meta, true, t0));
    assert!(agent.asks().is_empty());
    entries.push(mic(2_000, 3_000, "let me take a look at first"));
    assert!(controller.observe("m", &entries, &meta, true, t0));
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
    assert!(!controller.observe("m", &entries, &meta, false, t0));
    assert!(
        cards
            .wait_for(Duration::from_secs(2), |card| card.is_none())
            .is_some(),
        "the card clears when the lab turns off"
    );
    // Turning it back on with the old lines still present must not replay them.
    assert!(!controller.observe("m", &entries, &meta, true, t0));
    assert_eq!(agent.asks().len(), 1);

    entries.push(mic(4_000, 5_000, "let me take a look at the new line"));
    assert!(controller.observe(
        "m",
        &entries,
        &meta,
        true,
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
    controller.observe("m", &entries, &meta, true, Instant::now());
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
    controller.observe("other", &fresh, &meta, true, Instant::now());
    let mut next = fresh;
    next.push(mic(4_000, 5_000, "let me take a look"));
    controller.observe("other", &next, &meta, true, Instant::now());
    let completed = cards
        .wait_for(Duration::from_secs(2), |card| {
            matches!(
                card,
                Some(Card {
                    status: CardStatus::Complete { answer },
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
    let _lab = LabGuard::enable();
    let cards = Cards::default();
    let sink = cards.clone();
    let agent = Arc::new(FakeAgent::default().with_asks([Ask::WaitCancel]));
    let controller = Controller::new(agent.clone(), Arc::new(move |card| sink.push(card)));
    let meta = metadata();
    let t0 = Instant::now();
    let entries = vec![mic(0, 1_000, "let me take a look")];
    controller.prime("m", &[]);
    assert!(controller.observe("m", &entries, &meta, true, t0));
    let started = Instant::now();
    while agent.asks().is_empty() && started.elapsed() < Duration::from_secs(1) {
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(agent.asks().len(), 1);

    assert!(!controller.observe("m", &entries, &meta, false, t0 + Duration::from_secs(1)));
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
    assert!(controller.observe("m", &entries, &meta, true, t0));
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
        !controller.observe("m", &entries, &meta, true, t0 + Duration::from_secs(5)),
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
    let _lab = LabGuard::enable();
    for branch in ["lab_off", "meeting_change"] {
        let cards = Cards::default();
        let sink = cards.clone();
        let agent = Arc::new(FakeAgent::default().with_asks([Ask::WaitCancel]));
        let controller = Controller::new(agent, Arc::new(move |card| sink.push(card)));
        let meta = metadata();
        let t0 = Instant::now();
        let entries = vec![mic(0, 1_000, "let me take a look at old")];
        controller.prime("m", &[]);
        assert!(controller.observe("m", &entries, &meta, true, t0));
        let generation = controller.inner.lock().generation;
        if branch == "lab_off" {
            assert!(!controller.observe("m", &entries, &meta, false, t0));
        } else {
            assert!(!controller.observe("other", &entries, &meta, true, t0));
        }
        assert_ne!(
            controller.inner.lock().generation,
            generation,
            "{branch}: old generation invalidated"
        );
        let before = cards.all();
        controller.inner.finish(
            generation,
            "m",
            Some(&session("ses_test")),
            Ok("Question: stale\nStale answer."),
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
    assert!(controller.observe("m", &entries, &meta, true, t0));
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
    assert!(controller.observe("m", &entries, &meta, true, t0 + Duration::from_secs(5)));
    let completed = cards
        .wait_for(Duration::from_secs(2), |card| {
            matches!(
                card,
                Some(Card {
                    status: CardStatus::Complete { answer },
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
    assert!(controller.observe("m", &entries, &meta, true, t0));
    wait_until(|| !agent.asks().is_empty());

    // T2 supersedes T1 and blocks inside its interrupt of T1's shared session.
    entries.push(mic(2_000, 3_000, "let me take a look at second"));
    assert!(controller.observe(
        "m",
        &entries,
        &meta,
        true,
        t0 + TRIGGER_COOLDOWN + Duration::from_secs(1)
    ));
    assert!(gate.wait_entered(), "T2 reached its interrupt");
    // T3 supersedes T2 before T2 ever posts a prompt.
    entries.push(mic(4_000, 5_000, "let me take a look at third"));
    assert!(controller.observe(
        "m",
        &entries,
        &meta,
        true,
        t0 + 2 * TRIGGER_COOLDOWN + Duration::from_secs(2)
    ));
    gate.release();
    cards
        .wait_for(Duration::from_secs(2), |card| {
            matches!(
                card,
                Some(Card {
                    status: CardStatus::Complete { answer },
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
    assert!(controller.observe("m", &entries, &meta, true, t0));
    assert!(gate.wait_entered(), "T2 is still creating its session");
    entries.push(mic(2_000, 3_000, "let me take a look at third"));
    assert!(controller.observe(
        "m",
        &entries,
        &meta,
        true,
        t0 + TRIGGER_COOLDOWN + Duration::from_secs(1)
    ));
    gate.release();
    cards
        .wait_for(Duration::from_secs(2), |card| {
            matches!(
                card,
                Some(Card {
                    status: CardStatus::Complete { answer },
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
    assert!(controller.observe("m", &entries, &meta, true, t0));
    wait_until(|| !agent.asks().is_empty());

    controller.dismiss();
    assert!(gate.wait_entered(), "dismiss's interrupt is delayed");
    entries.push(mic(2_000, 3_000, "let me take a look at second"));
    assert!(controller.observe(
        "m",
        &entries,
        &meta,
        true,
        t0 + TRIGGER_COOLDOWN + Duration::from_secs(1)
    ));
    gate.release();
    cards
        .wait_for(Duration::from_secs(2), |card| {
            matches!(
                card,
                Some(Card {
                    status: CardStatus::Complete { answer },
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

#[path = "tests/lifecycle.rs"]
mod lifecycle;
