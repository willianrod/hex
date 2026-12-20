//! Process-wide meeting research lifecycle: the lab gate, the weak registries
//! of live controllers and active requests, and the lab-off and app-quit
//! reconciliation that reaches every live controller.

#[cfg(test)]
use std::sync::atomic::AtomicUsize;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex, MutexGuard, Weak};
use std::time::{Duration, Instant};

use super::{ActiveRequest, ControllerInner, SessionId};

/// Best-effort remote interrupt wait when Hex quits.
const QUIT_INTERRUPT_BUDGET: Duration = Duration::from_secs(2);

#[cfg(test)]
static TEST_LAB: AtomicUsize = AtomicUsize::new(0);

/// Whether Labs › Meeting research is on at the point work starts.
pub(crate) fn lab_enabled() -> bool {
    #[cfg(test)]
    if TEST_LAB.load(Ordering::Acquire) > 0 {
        return true;
    }
    crate::labs::meeting_research()
}

#[cfg(test)]
fn enable_test_lab() {
    TEST_LAB.fetch_add(1, Ordering::AcqRel);
}

#[cfg(test)]
fn disable_test_lab() {
    TEST_LAB.fetch_sub(1, Ordering::AcqRel);
}

#[cfg(test)]
pub(crate) struct LabGuard;

#[cfg(test)]
impl LabGuard {
    pub(crate) fn enable() -> Self {
        enable_test_lab();
        Self
    }
}

#[cfg(test)]
impl Drop for LabGuard {
    fn drop(&mut self) {
        disable_test_lab();
    }
}

/// A set of live weak references that never holds its members alive and
/// forgets dead entries as it is read or registered into.
struct LiveSet<T> {
    entries: Mutex<Vec<Weak<T>>>,
}

impl<T> LiveSet<T> {
    const fn new() -> Self {
        Self {
            entries: Mutex::new(Vec::new()),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Vec<Weak<T>>> {
        self.entries
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn register(&self, value: &Arc<T>) {
        let mut entries = self.lock();
        entries.retain(|weak| weak.strong_count() > 0);
        entries.push(Arc::downgrade(value));
    }

    fn live(&self) -> Vec<Arc<T>> {
        let mut entries = self.lock();
        entries.retain(|weak| weak.strong_count() > 0);
        entries.iter().filter_map(Weak::upgrade).collect()
    }
}

static CONTROLLERS: LiveSet<ControllerInner> = LiveSet::new();
static ACTIVE: LiveSet<ActiveRequest> = LiveSet::new();
/// The controller of the recording currently owning the global research
/// shortcut, if one has started and its wiring has activated it.
static SHORTCUT_TARGET: Mutex<Option<Weak<ControllerInner>>> = Mutex::new(None);

pub(super) fn set_shortcut_target(inner: &Arc<ControllerInner>) {
    *SHORTCUT_TARGET
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(Arc::downgrade(inner));
}

pub(super) fn clear_shortcut_target(inner: &Arc<ControllerInner>) {
    let mut target = SHORTCUT_TARGET
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if target
        .as_ref()
        .and_then(Weak::upgrade)
        .is_some_and(|current| Arc::ptr_eq(&current, inner))
    {
        *target = None;
    }
}

pub(super) fn active_shortcut_controller() -> Option<Arc<ControllerInner>> {
    let mut target = SHORTCUT_TARGET
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let current = target.as_ref().and_then(Weak::upgrade);
    if current.is_none() {
        *target = None;
    }
    current
}

pub(super) fn register_controller(inner: &Arc<ControllerInner>) {
    CONTROLLERS.register(inner);
}

pub(super) fn register_active(active: &Arc<ActiveRequest>) {
    ACTIVE.register(active);
}

fn cancel_active_tokens() {
    for active in ACTIVE.live() {
        active.cancel.store(true, Ordering::Release);
    }
}

/// Halts every live controller and gathers the remote interrupts they owe.
/// Both an active request's shared session and a pending interrupt left by a
/// superseded request are returned for the caller to send.
fn cancel_all_targets() -> Vec<(Arc<dyn super::Agent>, SessionId)> {
    cancel_active_tokens();
    CONTROLLERS
        .live()
        .into_iter()
        .filter_map(|controller| controller.quit_now())
        .map(|target| (target.agent, target.session))
        .collect()
}

/// Starts one detached thread per remote interrupt so a stalled service
/// cannot hold the caller. The receiver counts completions for bounded waits.
fn spawn_interrupts(
    targets: Vec<(Arc<dyn super::Agent>, SessionId)>,
) -> (std::sync::mpsc::Receiver<()>, usize) {
    let (sender, receiver) = std::sync::mpsc::channel();
    let mut pending = 0usize;
    for (agent, session) in targets {
        let sender = sender.clone();
        let spawned = std::thread::Builder::new()
            .name("hex-meeting-research-quit-interrupt".into())
            .spawn(move || {
                let _ = agent.interrupt(&session);
                let _ = sender.send(());
            });
        if spawned.is_ok() {
            pending += 1;
        }
    }
    drop(sender);
    (receiver, pending)
}

fn wait_interrupts(receiver: std::sync::mpsc::Receiver<()>, pending: usize, deadline: Instant) {
    let wait = QUIT_INTERRUPT_BUDGET.min(deadline.saturating_duration_since(Instant::now()));
    let wait_deadline = Instant::now() + wait;
    let mut pending = pending;
    while pending > 0 {
        let left = wait_deadline.saturating_duration_since(Instant::now());
        if left.is_zero() || receiver.recv_timeout(left).is_err() {
            break;
        }
        pending -= 1;
    }
}

/// Keeps in-flight research in step with Labs › Meeting research: turning it
/// off immediately cancels active requests, interrupts their remote sessions,
/// clears their cards, and resets detector state so re-enabling never replays
/// speech heard while off.
pub(crate) fn reconcile_lab(on: bool) {
    if on {
        return;
    }
    cancel_active_tokens();
    for controller in CONTROLLERS.live() {
        controller.lab_off_now();
    }
}

/// Clears active research cards, cancels every in-flight research request,
/// and makes a bounded best-effort remote interrupt of their sessions,
/// waiting no later than `deadline` (and at most [`QUIT_INTERRUPT_BUDGET`]).
pub(crate) fn cancel_all_until(deadline: Instant) {
    let targets = cancel_all_targets();
    if targets.is_empty() {
        return;
    }
    let (receiver, pending) = spawn_interrupts(targets);
    wait_interrupts(receiver, pending, deadline);
}

/// Bounded best-effort cancellation and remote interrupt from now.
pub(crate) fn cancel_all() {
    cancel_all_until(Instant::now() + QUIT_INTERRUPT_BUDGET);
}

/// Marks every controller quitting and starts remote interrupts without
/// waiting on the service, for non-macOS quit paths that cannot block their
/// caller.
pub(crate) fn cancel_all_async() {
    let targets = cancel_all_targets();
    if targets.is_empty() {
        return;
    }
    let (_receiver, _) = spawn_interrupts(targets);
}
