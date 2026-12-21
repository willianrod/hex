use std::collections::VecDeque;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use crate::meeting::research::{
    Agent, AgentUpdate, Answer, Card, CardUpdate, Deadline, Failure, MeetingMetadata, ModelRef,
    RequestContext, SessionId,
};
use crate::meeting::{MeetingSource, TranscriptEntry};
pub(super) fn entry(
    source: MeetingSource,
    start_ms: u64,
    end_ms: u64,
    text: &str,
) -> TranscriptEntry {
    TranscriptEntry {
        source,
        start_ms,
        end_ms,
        text: text.to_owned(),
        speaker: None,
    }
}

pub(super) fn mic(start_ms: u64, end_ms: u64, text: &str) -> TranscriptEntry {
    entry(MeetingSource::Microphone, start_ms, end_ms, text)
}

pub(super) fn system(start_ms: u64, end_ms: u64, text: &str) -> TranscriptEntry {
    entry(MeetingSource::System, start_ms, end_ms, text)
}

#[derive(Clone, Default)]
pub(super) struct Cards {
    inner: Arc<(Mutex<Vec<CardUpdate>>, Condvar)>,
}

impl Cards {
    pub(super) fn push(&self, update: CardUpdate) {
        let (lock, cvar) = &*self.inner;
        lock.lock().unwrap().push(update);
        cvar.notify_all();
    }

    pub(super) fn all(&self) -> Vec<Option<Card>> {
        self.inner
            .0
            .lock()
            .unwrap()
            .iter()
            .map(|update| update.card.clone())
            .collect()
    }

    pub(super) fn updates(&self) -> Vec<CardUpdate> {
        self.inner.0.lock().unwrap().clone()
    }

    pub(super) fn wait_for(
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
pub(super) enum Ask {
    Reply(&'static str),
    Fail(Failure),
    Stream {
        updates: Vec<AgentUpdate>,
        result: Result<&'static str, Failure>,
    },
    StreamWaitCancel {
        updates: Vec<AgentUpdate>,
    },
    WaitCancel,
}

#[derive(Default)]
pub(super) struct Gate {
    state: Mutex<(bool, bool)>,
    changed: Condvar,
}

impl Gate {
    pub(super) fn enter_and_wait(&self) {
        let mut state = self.state.lock().unwrap();
        state.0 = true;
        self.changed.notify_all();
        while !state.1 {
            state = self.changed.wait(state).unwrap();
        }
    }

    pub(super) fn wait_entered(&self) -> bool {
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

    pub(super) fn release(&self) {
        let mut state = self.state.lock().unwrap();
        state.1 = true;
        self.changed.notify_all();
    }
}

#[derive(Default)]
pub(super) struct FakeAgent {
    create_results: Mutex<VecDeque<Result<String, Failure>>>,
    behaviors: Mutex<VecDeque<Ask>>,
    created: Mutex<Vec<String>>,
    create_deadlines: Mutex<Vec<Deadline>>,
    ask_deadlines: Mutex<Vec<Deadline>>,
    asks: Mutex<Vec<(String, String)>>,
    interrupted: Mutex<Vec<String>>,
    interrupt_results: Mutex<VecDeque<Result<(), Failure>>>,
    events: Mutex<Vec<String>>,
    create_gate: Mutex<Option<Arc<Gate>>>,
    interrupt_gate: Mutex<Option<Arc<Gate>>>,
    answer_model: Mutex<Option<ModelRef>>,
}

impl FakeAgent {
    pub(super) fn with_creates(
        self,
        results: impl IntoIterator<Item = Result<String, Failure>>,
    ) -> Self {
        self.create_results.lock().unwrap().extend(results);
        self
    }

    pub(super) fn with_asks(self, asks: impl IntoIterator<Item = Ask>) -> Self {
        self.behaviors.lock().unwrap().extend(asks);
        self
    }

    pub(super) fn with_interrupt_results(
        self,
        results: impl IntoIterator<Item = Result<(), Failure>>,
    ) -> Self {
        self.interrupt_results.lock().unwrap().extend(results);
        self
    }

    pub(super) fn with_create_gate(self, gate: Arc<Gate>) -> Self {
        *self.create_gate.lock().unwrap() = Some(gate);
        self
    }

    pub(super) fn with_interrupt_gate(self, gate: Arc<Gate>) -> Self {
        *self.interrupt_gate.lock().unwrap() = Some(gate);
        self
    }

    pub(super) fn with_answer_model(self, model: Option<ModelRef>) -> Self {
        *self.answer_model.lock().unwrap() = model;
        self
    }

    pub(super) fn events(&self) -> Vec<String> {
        self.events.lock().unwrap().clone()
    }

    pub(super) fn created(&self) -> Vec<String> {
        self.created.lock().unwrap().clone()
    }

    pub(super) fn asks(&self) -> Vec<(String, String)> {
        self.asks.lock().unwrap().clone()
    }

    pub(super) fn create_deadlines(&self) -> Vec<Deadline> {
        self.create_deadlines.lock().unwrap().clone()
    }

    pub(super) fn ask_deadlines(&self) -> Vec<Deadline> {
        self.ask_deadlines.lock().unwrap().clone()
    }

    pub(super) fn interrupted(&self) -> Vec<String> {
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
        on_update: &mut dyn FnMut(AgentUpdate),
    ) -> Result<Answer, Failure> {
        self.ask_deadlines.lock().unwrap().push(request.deadline());
        self.asks
            .lock()
            .unwrap()
            .push((session.as_str().to_owned(), prompt.to_owned()));
        self.events
            .lock()
            .unwrap()
            .push(format!("ask {}", session.as_str()));
        let model = self.answer_model.lock().unwrap().clone();
        let text = match self
            .behaviors
            .lock()
            .unwrap()
            .pop_front()
            .unwrap_or(Ask::Reply("Question: What is next?\nThe answer."))
        {
            Ask::Reply(reply) => reply.to_owned(),
            Ask::Fail(failure) => return Err(failure),
            Ask::Stream { updates, result } => {
                for update in updates {
                    on_update(update);
                }
                result.map(str::to_owned)?
            }
            Ask::StreamWaitCancel { updates } => {
                for update in updates {
                    on_update(update);
                }
                wait_for_cancel(request)?
            }
            Ask::WaitCancel => wait_for_cancel(request)?,
        };
        Ok(Answer { text, model })
    }

    fn interrupt(&self, session: &SessionId) -> Result<(), Failure> {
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
        self.interrupt_results
            .lock()
            .unwrap()
            .pop_front()
            .unwrap_or(Ok(()))
    }
}

fn wait_for_cancel(request: RequestContext<'_>) -> Result<String, Failure> {
    let started = Instant::now();
    while started.elapsed() < Duration::from_secs(3) {
        if request.cancel().load(Ordering::Acquire) {
            return Err(Failure::Cancelled);
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    Ok("Question: late?\nlate".into())
}

pub(super) fn session(id: &str) -> SessionId {
    SessionId::parse(id).unwrap()
}

pub(super) fn wait_until(mut ready: impl FnMut() -> bool) {
    let started = Instant::now();
    while !ready() && started.elapsed() < Duration::from_secs(2) {
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(ready(), "condition not met before timeout");
}

pub(super) fn metadata() -> MeetingMetadata {
    MeetingMetadata {
        title: "Design sync".into(),
        app: Some("Zoom".into()),
        calendar_title: Some("Weekly design sync".into()),
        attendees: vec!["Dana".into(), "River".into()],
        transcript_language: Some("en".into()),
        ..Default::default()
    }
}
