//! Shared fixture state and runtime helpers for the research overlay tests.

use std::time::{Duration, Instant};

use rune::Runtime;

use super::super::metrics::WindowLabs;
use super::super::recording_switches;
use super::super::{Capsule, Kind, Recording};
use crate::meeting::research::opencode::OpenCodeAgent;
use crate::meeting::research::{CardStatus, Controller};

/// Every interface language covered by `desktop/i18n`.
pub(super) const LANGUAGES: [&str; 12] = [
    "pl", "zh", "zh-Hant", "ja", "de", "es", "uk", "pt", "fr", "ru", "hu", "tr",
];

/// Restores English when a test switches the interface language.
pub(super) struct English;

impl Drop for English {
    fn drop(&mut self) {
        crate::desktop::i18n::apply(Some("en"));
    }
}

pub(super) fn live_recording() -> Kind {
    Kind::Recording(Recording {
        id: "research-meeting".into(),
        title: "Design sync".into(),
        started: Instant::now() - Duration::from_secs(30),
        automatic: false,
        warning: None,
    })
}

pub(super) fn research_size() -> (f32, f32) {
    recording_switches::fixed_window_with(
        0.0,
        WindowLabs {
            radar: false,
            research: true,
        },
    )
}

pub(super) fn frame_n(rt: &mut Runtime<Capsule>, frames: usize) {
    for _ in 0..frames {
        rt.frame(1.0 / 60.0);
    }
    rt.settle_all();
    rt.frame(0.0);
}

pub(super) fn tap(rt: &mut Runtime<Capsule>, key: &str) {
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("missing {key}"));
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    frame_n(rt, 2);
}

pub(super) fn working() -> CardStatus {
    CardStatus::Working {
        progress: Default::default(),
        answer: String::new(),
    }
}

pub(super) fn test_controller() -> Controller {
    Controller::new(
        std::sync::Arc::new(OpenCodeAgent::new()),
        std::sync::Arc::new(|_| {}),
    )
}
