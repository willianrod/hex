//! The research request contract shared by the controller and its agent
//! adapters: absolute deadlines, the stop token, validated session ids, and
//! the card/failure types returned across the boundary.

use std::fmt;
use std::sync::Mutex;
use std::sync::MutexGuard;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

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
