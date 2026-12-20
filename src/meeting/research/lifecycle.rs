//! Process-wide meeting research lifecycle: the lab gate, the weak registries
//! of live controllers and active requests, and the lab-off and app-quit
//! reconciliation that reaches every live controller.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant};

use super::{ActiveRequest, ControllerInner, SessionId};

/// Best-effort remote interrupt wait when Hex quits.
const QUIT_INTERRUPT_BUDGET: Duration = Duration::from_secs(2);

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
fn set_test_lab(on: bool) {
    if on {
        TEST_LAB.fetch_add(1, Ordering::AcqRel);
    } else {
        TEST_LAB.fetch_sub(1, Ordering::AcqRel);
    }
}

#[cfg(test)]
pub(crate) struct LabGuard;

#[cfg(test)]
impl LabGuard {
    pub(crate) fn enable() -> Self {
        set_test_lab(true);
        Self
    }
}

#[cfg(test)]
impl Drop for LabGuard {
    fn drop(&mut self) {
        set_test_lab(false);
    }
}

static CONTROLLERS: Mutex<Vec<Weak<ControllerInner>>> = Mutex::new(Vec::new());

pub(super) fn register_controller(inner: &Arc<ControllerInner>) {
    let mut registry = CONTROLLERS
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    registry.retain(|weak| weak.strong_count() > 0);
    registry.push(Arc::downgrade(inner));
}

fn live_controllers() -> Vec<Arc<ControllerInner>> {
    let mut registry = CONTROLLERS
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    registry.retain(|weak| weak.strong_count() > 0);
    registry.iter().filter_map(Weak::upgrade).collect()
}

static ACTIVE: Mutex<Vec<Weak<ActiveRequest>>> = Mutex::new(Vec::new());

pub(super) fn register_active(active: &Arc<ActiveRequest>) {
    let mut registry = ACTIVE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    registry.retain(|weak| weak.strong_count() > 0);
    registry.push(Arc::downgrade(active));
}

fn cancel_active_tokens() {
    let mut registry = ACTIVE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    registry.retain(|weak| {
        if let Some(active) = weak.upgrade() {
            active.cancel.store(true, Ordering::Release);
            true
        } else {
            false
        }
    });
}

fn active_interrupts() -> Vec<(Arc<dyn super::Agent>, SessionId)> {
    let mut registry = ACTIVE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let mut targets = Vec::new();
    for weak in std::mem::take(&mut *registry) {
        if let Some(active) = weak.upgrade() {
            active.cancel.store(true, Ordering::Release);
            if let Some(session) = active.session() {
                targets.push((Arc::clone(&active.agent), session));
            }
        }
    }
    targets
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
    for controller in live_controllers() {
        controller.lab_off_now();
    }
}

/// Clears active research cards, cancels every in-flight research request,
/// and makes a bounded best-effort remote interrupt of any active session
/// when the app quits.
pub(crate) fn cancel_all() {
    for controller in live_controllers() {
        controller.quit_now();
    }
    let targets = active_interrupts();
    if targets.is_empty() {
        return;
    }
    let (sender, receiver) = std::sync::mpsc::channel();
    let mut pending = 0usize;
    for (agent, session) in targets {
        let sender = sender.clone();
        let spawned = std::thread::Builder::new()
            .name("hex-meeting-research-quit-interrupt".into())
            .spawn(move || {
                agent.interrupt(&session);
                let _ = sender.send(());
            });
        if spawned.is_ok() {
            pending += 1;
        }
    }
    drop(sender);
    let deadline = Instant::now() + QUIT_INTERRUPT_BUDGET;
    while pending > 0 {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() || receiver.recv_timeout(left).is_err() {
            break;
        }
        pending -= 1;
    }
}
