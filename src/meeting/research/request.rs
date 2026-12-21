//! The research request contract shared by the controller and its agent
//! adapters: absolute deadlines, the stop token, validated session ids, and
//! the card/failure types returned across the boundary.

use std::fmt;
use std::sync::MutexGuard;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use super::{Agent, AgentUpdate, ControllerInner, RequestPlan};

/// One in-flight research request inside its meeting's controller: the
/// agent port, its cancellation token, the shared session id it acquired,
/// and its explicit trigger question.
pub(super) struct ActiveRequest {
    pub(super) agent: Arc<dyn Agent>,
    pub(super) cancel: AtomicBool,
    pub(super) session: Mutex<Option<SessionId>>,
    /// The explicit question from the trigger, if any, so streamed replies
    /// never mistake the agent's interpreted question for a user-stated one.
    pub(super) explicit_question: Option<String>,
    /// Set once the worker reaches its prompt so cancelling a request that
    /// never started never interrupts the shared session.
    pub(super) prompted: AtomicBool,
}

impl ActiveRequest {
    pub(super) fn session(&self) -> Option<SessionId> {
        self.session
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }

    pub(super) fn set_session(&self, session: &SessionId) {
        *self
            .session
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(session.clone());
    }

    pub(super) fn mark_prompted(&self) {
        self.prompted.store(true, Ordering::Release);
    }

    pub(super) fn has_prompted(&self) -> bool {
        self.prompted.load(Ordering::Acquire)
    }
}

/// A best-effort remote interrupt queued for one shared session, skipped
/// once a newer request has taken over that session.
pub(super) struct InterruptTarget {
    pub(super) agent: Arc<dyn Agent>,
    pub(super) session: SessionId,
    /// Once a request at or after this generation has prompted the same
    /// shared session, this interrupt is obsolete: the newer request
    /// interrupted the old run before posting its own prompt.
    pub(super) before_generation: u64,
}

/// One absolute deadline shared by every stage of a research request.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Deadline {
    at: Instant,
}

impl Deadline {
    pub fn after(timeout: Duration) -> Self {
        Self {
            at: Instant::now() + timeout,
        }
    }

    pub fn remaining(self) -> Duration {
        self.at.saturating_duration_since(Instant::now())
    }

    pub fn expired(self) -> bool {
        self.remaining().is_zero()
    }

    pub(super) fn capped(self, budget: Duration) -> Self {
        Self {
            at: self.at.min(Instant::now() + budget),
        }
    }
}

/// A friendly failure class the card renders in the interface language.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Failure {
    NotRunning,
    Outdated,
    SessionFailed,
    RequestFailed,
    WorkspaceUnavailable,
    ModelFailed,
    EmptyAnswer,
    TimedOut,
    SessionLost,
    ReadOnlyUnverified,
    Cancelled,
}

/// The id OpenCode assigned to a research session. Only `ses_...` ids fit
/// in request paths, and the type keeps an empty placeholder out of the
/// controller state.
#[derive(Clone, Debug, Eq, PartialEq, Hash)]
pub struct SessionId(String);

impl SessionId {
    pub fn parse(id: impl Into<String>) -> Result<Self, Failure> {
        let id = id.into();
        let valid = id.starts_with("ses_")
            && id.len() > 4
            && id.len() <= 128
            && id
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'));
        if valid {
            Ok(Self(id))
        } else {
            Err(Failure::SessionFailed)
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for SessionId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

/// An OpenCode `provider/model` reference: the configured research model or
/// the model that answered a request.
#[derive(Clone, Debug, Eq, PartialEq, Hash)]
pub struct ModelRef {
    pub provider: String,
    pub id: String,
}

impl ModelRef {
    /// Parses a saved `provider/model` setting; blank or malformed values are
    /// `None` so research falls back to OpenCode's default model.
    pub fn parse(saved: &str) -> Option<Self> {
        let (provider, id) = crate::meeting::generator::parse_model(saved)?;
        Some(Self {
            provider: provider.to_owned(),
            id: id.to_owned(),
        })
    }
}

impl fmt::Display for ModelRef {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}/{}", self.provider, self.id)
    }
}

/// One research answer and the model that answered it, when the service
/// named one.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Answer {
    pub text: String,
    pub model: Option<ModelRef>,
}

/// The deadline, cancellation token, and lab/quit gate for one research
/// request or best-effort remote interrupt. Normal requests also carry the
/// per-meeting prompt gate so a prompt is posted in order with interrupts.
#[derive(Clone, Copy)]
pub struct RequestContext<'a> {
    deadline: Deadline,
    cancel: &'a AtomicBool,
    gate: Option<&'a Mutex<()>>,
    /// Normal requests stop when Labs › Meeting research turns off or Hex
    /// begins quitting. Best-effort interrupts keep only their transport
    /// deadline.
    gated: bool,
}

impl<'a> RequestContext<'a> {
    pub fn new(deadline: Deadline, cancel: &'a AtomicBool, gate: &'a Mutex<()>) -> Self {
        Self {
            deadline,
            cancel,
            gate: Some(gate),
            gated: true,
        }
    }

    /// A best-effort transport call whose only stop is its short deadline.
    pub fn transport(deadline: Deadline, cancel: &'a AtomicBool) -> Self {
        Self {
            deadline,
            cancel,
            gate: None,
            gated: false,
        }
    }

    pub fn capped(self, budget: Duration) -> Self {
        Self {
            deadline: self.deadline.capped(budget),
            cancel: self.cancel,
            gate: self.gate,
            gated: self.gated,
        }
    }

    pub fn deadline(self) -> Deadline {
        self.deadline
    }

    pub fn cancel(self) -> &'a AtomicBool {
        self.cancel
    }

    /// Serializes a prompt's baseline read and submission with remote
    /// interrupts for the same meeting session.
    pub fn prompt_gate(&self) -> Option<MutexGuard<'a, ()>> {
        self.gate
            .map(|gate| gate.lock().unwrap_or_else(|poisoned| poisoned.into_inner()))
    }

    pub fn stopped(self) -> bool {
        self.cancel.load(Ordering::Acquire)
            || (self.gated && (!super::lab_enabled() || crate::desktop::process_exit::quitting()))
    }

    pub fn remaining(self) -> Result<Duration, Failure> {
        if self.stopped() {
            return Err(Failure::Cancelled);
        }
        let left = self.deadline.remaining();
        if left.is_zero() {
            Err(Failure::TimedOut)
        } else {
            Ok(left)
        }
    }
}

pub(super) fn run_request(inner: Arc<ControllerInner>, plan: RequestPlan) {
    let context = RequestContext::new(plan.deadline, &plan.request.cancel, &inner.remote_gate);
    if context.stopped() {
        return;
    }
    let session = {
        let _creating = inner
            .session_create
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let existing = {
            let state = inner.lock();
            if !plan.identity.is_current(&state) {
                return;
            }
            state.session.clone()
        };
        match existing {
            Some(session) => session,
            None => match inner.agent.create_session(&plan.title, context) {
                Ok(session) => {
                    let mut state = inner.lock();
                    if state.meeting_id.as_deref() == Some(plan.identity.meeting_id.as_str())
                        && state.session.is_none()
                    {
                        state.session = Some(session.clone());
                    }
                    if !plan.identity.is_current(&state) || context.stopped() {
                        return;
                    }
                    session
                }
                Err(failure) => {
                    let should_finish = {
                        let state = inner.lock();
                        plan.identity.is_current(&state) && !context.stopped()
                    };
                    if should_finish {
                        inner.finish(&plan.identity, None, Err(failure));
                    }
                    return;
                }
            },
        }
    };
    if context.stopped() {
        return;
    }
    plan.request.set_session(&session);
    if plan.deadline.expired() {
        inner.finish(&plan.identity, Some(&session), Err(Failure::TimedOut));
        return;
    }
    let agent = Arc::clone(&inner.agent);
    inner.interrupt_under_gate(|state| {
        if !plan.identity.is_current(state) || context.stopped() {
            return None;
        }
        state
            .pending_interrupt
            .clone()
            .map(|session| (Arc::clone(&agent), session))
    });
    if context.stopped() {
        return;
    }
    plan.request.mark_prompted();
    let mut on_update = |update: AgentUpdate| {
        inner.stream_update(&plan.identity, update);
    };
    let result = inner
        .agent
        .ask(&session, &plan.prompt, context, &mut on_update);
    if context.stopped() {
        return;
    }
    match result {
        Ok(reply) => inner.finish(&plan.identity, Some(&session), Ok(&reply)),
        Err(failure) => inner.finish(&plan.identity, Some(&session), Err(failure)),
    }
}
