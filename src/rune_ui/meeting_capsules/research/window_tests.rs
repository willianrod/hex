//! Two-window research card behavior: the pill and panel share one card state,
//! but only the window currently drawing the card may announce and scroll,
//! and a panel shown during an active recording must preserve shared research.

use std::sync::Arc;

use rune::Runtime;

use super::super::metrics::{
    RESEARCH_WINDOW_EXTRA, auto_started_window_size, call_ended_window_size, reminder_window_size,
    research_only_window_size,
};
use super::super::tests::runtime;
use super::super::{Capsule, Kind, PillModel, State};
use super::test_support::{frame_n, live_recording, research_size, tap, test_controller, working};
use crate::app_settings::MeetingIndicatorCorner;
use crate::meeting::detection::{MeetingCandidate, MeetingSource, OfferId};
use crate::meeting::research::{Card, CardStatus, CardUpdate, LabGuard, Progress};
use crate::meeting::watcher::ControllerEvent;

fn shared_capsule(kind: Kind, size: (f32, f32), shared: &super::State) -> Runtime<Capsule> {
    let (mut rt, _, _) = runtime(kind, false, true, size);
    let research = shared.clone();
    rt.update(move |capsule, _| capsule.research = research);
    rt
}

fn call_ended() -> Kind {
    Kind::CallEnded {
        app: "Zoom".into(),
        application: None,
        stops: None,
    }
}

fn auto_started() -> Kind {
    Kind::AutoStarted {
        title: "Design sync".into(),
        app: "Zoom".into(),
        application: None,
    }
}

fn anchor(corner: MeetingIndicatorCorner) -> super::super::screen::Anchor {
    super::super::screen::Anchor {
        corner,
        display: None,
    }
}

fn rect(rt: &Runtime<Capsule>, key: &str) -> [f32; 4] {
    element(rt, key).rect
}

fn assert_inside(inner: [f32; 4], outer: [f32; 4], what: &str) {
    assert!(
        inner[0] >= outer[0] - 0.5
            && inner[1] >= outer[1] - 0.5
            && inner[0] + inner[2] <= outer[0] + outer[2] + 0.5
            && inner[1] + inner[3] <= outer[1] + outer[3] + 0.5,
        "{what}: {inner:?} outside {outer:?}"
    );
}

fn disjoint_vertical(a: [f32; 4], b: [f32; 4]) -> bool {
    a[1] + a[3] <= b[1] + 0.5 || b[1] + b[3] <= a[1] + 0.5
}

fn show_auto_started(
    rt: &mut Runtime<Capsule>,
    corner: MeetingIndicatorCorner,
    shared: &super::State,
) {
    let research = shared.clone();
    rt.update(move |capsule, tx| {
        capsule.corner = corner;
        capsule.research = research;
        capsule.show(auto_started(), Default::default(), anchor(corner), None, tx);
    });
    frame_n(rt, 8);
}

fn apply_card(rt: &mut Runtime<Capsule>, update: &CardUpdate) {
    let update = update.clone();
    rt.update(move |capsule, tx| {
        assert!(capsule.apply_research_card_tx(&update, Some(tx)));
        capsule.stir(tx);
    });
    frame_n(rt, 8);
}

fn deliver(pill: &mut Runtime<Capsule>, panel: &mut Runtime<Capsule>, update: &CardUpdate) {
    let update_pill = update.clone();
    pill.update(move |capsule, tx| {
        if capsule.apply_research_card_tx(&update_pill, Some(tx)) {
            capsule.stir(tx);
        }
    });
    let update_panel = update.clone();
    panel.update(move |capsule, tx| {
        if capsule.apply_research_card_tx(&update_panel, Some(tx)) {
            capsule.stir(tx);
        }
    });
}

fn element(rt: &Runtime<Capsule>, key: &str) -> rune::ElementInfo {
    rt.elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some(key))
        .unwrap_or_else(|| panic!("missing {key}"))
}

fn a11y_nodes(value: &serde_json::Value, out: &mut Vec<serde_json::Value>) {
    out.push(value.clone());
    for child in value["children"].as_array().into_iter().flatten() {
        a11y_nodes(child, out);
    }
}

fn a11y_status_names(rt: &Runtime<Capsule>, wanted: &str) -> Vec<(String, Vec<String>)> {
    let tree = rt.accessibility_json();
    let mut all = Vec::new();
    a11y_nodes(&tree, &mut all);
    all.into_iter()
        .filter(|node| node["role"].as_str() == Some("status"))
        .filter_map(|node| {
            let name = node["name"].as_str()?.to_owned();
            name.contains(wanted).then(|| {
                let states = node["states"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|state| state.as_str().map(str::to_owned))
                    .collect();
                (name, states)
            })
        })
        .collect()
}

#[test]
fn call_ended_two_window_completion_scrolls_visible_panel_and_announces_once() {
    let _lab = LabGuard::enable();
    let shared = super::State::default();
    let controller = test_controller();
    let generation = controller.generation();
    let owner = controller.owner();
    shared.install(controller.clone(), "research-meeting", generation);

    // The call-ended prompt dismissed the pill; only the panel draws the card.
    let mut pill = shared_capsule(live_recording(), research_size(), &shared);
    pill.update(|capsule, _| capsule.close());
    let mut panel = shared_capsule(call_ended(), call_ended_window_size(), &shared);
    frame_n(&mut pill, 8);
    frame_n(&mut panel, 8);

    let answer = (0..30)
        .map(|index| format!("Line {index}: the streamed answer keeps going."))
        .collect::<Vec<_>>()
        .join("\n");
    let working_update = CardUpdate {
        owner,
        generation,
        card: Some(Card {
            save: crate::meeting::research::SaveState::Ready,
            question: None,
            status: CardStatus::Working {
                progress: Progress::WritingAnswer,
                answer: answer.clone(),
            },
        }),
    };
    deliver(&mut pill, &mut panel, &working_update);
    frame_n(&mut panel, 60);
    assert_eq!(panel.scroll_pinned("research-answer-scroll"), Some(true));
    assert_eq!(panel.scroll_at_bottom("research-answer-scroll"), Some(true));

    let question = "What did we decide about the pricing and renewal plan?";
    let resolved_update = CardUpdate {
        owner,
        generation,
        card: Some(Card {
            save: crate::meeting::research::SaveState::Ready,
            question: Some(question.into()),
            status: CardStatus::Working {
                progress: Progress::WritingAnswer,
                answer: answer.clone(),
            },
        }),
    };
    deliver(&mut pill, &mut panel, &resolved_update);
    frame_n(&mut panel, 4);
    let announced = a11y_status_names(&panel, "Question:");
    assert_eq!(
        announced.len(),
        1,
        "the visible panel announces the resolved question once: {announced:?}"
    );
    assert!(
        announced[0].0.contains(question)
            && announced[0].1.iter().any(|state| state == "live-polite"),
        "resolved question is a polite live status: {announced:?}"
    );
    assert!(
        a11y_status_names(&pill, "Question:").is_empty(),
        "the hidden pill must not announce the resolved question"
    );

    let complete_update = CardUpdate {
        owner,
        generation,
        card: Some(Card {
            save: crate::meeting::research::SaveState::Ready,
            question: Some(question.into()),
            status: CardStatus::Complete {
                answer: answer.clone(),
                model: None,
                sources: Vec::new(),
            },
        }),
    };
    deliver(&mut pill, &mut panel, &complete_update);
    frame_n(&mut panel, 60);

    assert_eq!(panel.scroll_pinned("research-answer-scroll"), Some(false));
    assert_eq!(
        panel.scroll_at_bottom("research-answer-scroll"),
        Some(false)
    );
    let scroll = element(&panel, "research-answer-scroll").rect;
    let answer_rect = element(&panel, "research-answer").rect;
    assert!(
        answer_rect[1] >= scroll[1] - 0.5,
        "completion starts the visible card at the top: answer {answer_rect:?} in {scroll:?}"
    );
    let ready = a11y_status_names(&panel, "Answer ready");
    assert_eq!(
        ready.len(),
        1,
        "the visible panel announces completion once: {ready:?}"
    );
    assert!(
        ready[0].1.iter().any(|state| state == "live-polite"),
        "completion is a polite live status: {ready:?}"
    );
    assert!(
        a11y_status_names(&pill, "Answer ready").is_empty(),
        "the hidden pill must not announce completion"
    );
    let card = shared.card().expect("shared card remains complete");
    assert!(card.is_complete());
}

fn candidate() -> MeetingCandidate {
    MeetingCandidate {
        key: "meeting-slack".into(),
        title: "Slack huddle".into(),
        source: MeetingSource::SlackHuddle,
        application: Some("com.tinyspeck.slackmacgap".into()),
        named: false,
        site: None,
        application_name: Some("Slack".into()),
        call: None,
        web_app: None,
    }
}

fn reminder_meeting() -> crate::calendar::CalendarMeeting {
    let start_ms = crate::calendar::wall_clock_ms() + 59_000;
    crate::calendar::CalendarMeeting {
        id: "design-sync".into(),
        title: "Design sync".into(),
        start_ms,
        end_ms: start_ms + 30 * 60_000,
        attendees: vec![],
        link: None,
    }
}

#[test]
fn auto_started_panel_stacks_shared_research_without_overlap_and_keeps_controls_usable() {
    let _lab = LabGuard::enable();
    let shared = super::State::default();
    let controller = test_controller();
    let generation = controller.generation();
    let owner = controller.owner();
    shared.install(controller.clone(), "research-meeting", generation);
    let size = auto_started_window_size();
    assert_eq!(size.0, 300.0);
    assert!(size.1 >= 64.0 + RESEARCH_WINDOW_EXTRA - 0.5, "{size:?}");
    let question = "What is the plan?";
    let update = CardUpdate {
        owner,
        generation,
        card: Some(Card {
            save: crate::meeting::research::SaveState::Ready,
            question: Some(question.into()),
            status: working(),
        }),
    };

    for corner in [
        MeetingIndicatorCorner::TopLeft,
        MeetingIndicatorCorner::TopRight,
        MeetingIndicatorCorner::BottomLeft,
        MeetingIndicatorCorner::BottomRight,
    ] {
        let (mut panel, _, _) = runtime(call_ended(), false, true, size);
        let research = shared.clone();
        panel.update(move |capsule, tx| {
            capsule.research = research;
            capsule.stir(tx);
        });
        frame_n(&mut panel, 2);
        apply_card(&mut panel, &update);
        assert!(shared.card().is_some());

        // The automatic-start notice replaces the call-ended state while the
        // recording (and its open research card) continues unchanged.
        show_auto_started(&mut panel, corner, &shared);
        assert!(matches!(panel.state.state, State::AutoStarted { .. }));
        assert!(
            shared.card().is_some(),
            "AutoStarted must preserve the shared research card: {corner:?}"
        );
        assert!(
            shared.has_controller(),
            "AutoStarted must not tear down the shared research controller"
        );

        let body = rect(&panel, "pill");
        let card = rect(&panel, "research-card");
        assert!(
            disjoint_vertical(card, body),
            "{corner:?}: research card {card:?} overlaps AutoStarted notice {body:?}"
        );
        assert_inside(body, [0., 0., size.0, size.1], "AutoStarted notice");
        assert_inside(card, [0., 0., size.0, size.1], "research card");
        let status = element(&panel, "pill");
        assert_eq!(status.role, "status");
        let label = status.accessible_name.unwrap_or_default();
        assert!(
            label.contains("Recording") && label.contains("Design sync"),
            "{corner:?}: AutoStarted status label {label:?}"
        );
        for (key, name) in [("stop", "Stop"), ("close-box", "Close")] {
            let control = element(&panel, key);
            assert_eq!(control.role, "button", "{corner:?} {key}");
            assert_eq!(
                control.accessible_name.as_deref(),
                Some(name),
                "{corner:?} {key}"
            );
            assert!(control.focusable, "{corner:?} {key}");
            assert_inside(control.rect, body, key);
        }
        let heading = element(&panel, "research-question-row");
        assert_eq!(heading.role, "heading");
        assert_eq!(heading.accessible_name.as_deref(), Some(question));
        let research_status = element(&panel, "research-status");
        assert_eq!(research_status.role, "status");
        assert_eq!(
            research_status.accessible_name.as_deref(),
            Some("Checking the meeting and workspace…")
        );
        let close = element(&panel, "research-close");
        assert_eq!(close.role, "button");
        assert_eq!(close.accessible_name.as_deref(), Some("Close"));
        assert!(close.focusable);
        assert_inside(close.rect, card, "research-close");
        let copy = element(&panel, "research-copy");
        assert_eq!(copy.accessible_name.as_deref(), Some("Copy"));
        assert!(copy.disabled);
        let save = element(&panel, "research-save");
        assert_eq!(save.accessible_name.as_deref(), Some("Save"));
        assert!(save.disabled);
    }
}

#[test]
fn auto_started_controls_send_stop_and_dismiss_without_dropping_the_card() {
    let _lab = LabGuard::enable();
    let shared = super::State::default();
    let controller = test_controller();
    let generation = controller.generation();
    let owner = controller.owner();
    shared.install(controller.clone(), "research-meeting", generation);
    let size = auto_started_window_size();
    let update = CardUpdate {
        owner,
        generation,
        card: Some(Card {
            save: crate::meeting::research::SaveState::Ready,
            question: Some("Still researching?".into()),
            status: working(),
        }),
    };

    // Stop & transcribe remains the notice action with the card open.
    let (mut stop_panel, commands, _) = runtime(auto_started(), false, true, size);
    let research = shared.clone();
    stop_panel.update(move |capsule, tx| {
        capsule.research = research;
        capsule.stir(tx);
    });
    apply_card(&mut stop_panel, &update);
    tap(&mut stop_panel, "stop");
    assert!(matches!(
        commands.try_recv(),
        Ok(crate::meeting::watcher::ControllerCommand::Stop)
    ));
    assert!(!stop_panel.state.is_shown());

    // The notice ✕ dismisses the notice, leaving the research card alone in
    // the same panel window and sending no recording command.
    let (mut panel, commands, _) = runtime(auto_started(), false, true, size);
    let research = shared.clone();
    panel.update(move |capsule, tx| {
        capsule.research = research;
        capsule.stir(tx);
    });
    apply_card(&mut panel, &update);
    tap(&mut panel, "close-box");
    frame_n(&mut panel, 4);
    assert!(commands.try_recv().is_err());
    assert!(matches!(panel.state.state, State::AutoStarted { .. }));
    assert!(panel.state.card_only);
    assert!(
        panel.find("pill").is_none(),
        "the notice yields the panel window to the card-only surface"
    );
    assert!(panel.find("research-card").is_some());
    assert!(panel.find("research-close").is_some());
    tap(&mut panel, "research-close");
    frame_n(&mut panel, 8);
    assert!(panel.state.research.card().is_none());
    assert!(!panel.state.is_shown());
}

#[test]
fn auto_started_notice_timeout_keeps_the_card_in_the_same_panel_window() {
    let _lab = LabGuard::enable();
    let shared = super::State::default();
    let controller = test_controller();
    let generation = controller.generation();
    let owner = controller.owner();
    shared.install(controller.clone(), "research-meeting", generation);
    let size = auto_started_window_size();
    let update = CardUpdate {
        owner,
        generation,
        card: Some(Card {
            save: crate::meeting::research::SaveState::Ready,
            question: Some("Wait for me?".into()),
            status: working(),
        }),
    };
    let (mut panel, _, _) = runtime(auto_started(), false, true, size);
    let resizes = Arc::new(std::sync::Mutex::new(Vec::new()));
    let sink = resizes.clone();
    let research = shared.clone();
    panel.update(move |capsule, tx| {
        capsule.research = research;
        capsule.resize = Some(Arc::new(move |size| sink.lock().unwrap().push(size)));
        capsule.stir(tx);
    });
    apply_card(&mut panel, &update);
    panel.update(|capsule, _| capsule.expire_panel());
    frame_n(&mut panel, 8);
    assert!(matches!(panel.state.state, State::AutoStarted { .. }));
    assert!(panel.state.card_only);
    assert!(panel.find("pill").is_none());
    assert!(panel.find("research-card").is_some());
    assert_eq!(
        resizes.lock().unwrap().last().copied(),
        Some(research_only_window_size())
    );
    tap(&mut panel, "research-close");
    frame_n(&mut panel, 8);
    assert!(panel.state.research.card().is_none());
    assert!(!panel.state.is_shown());

    // Without a card the notice timeout still closes the capsule as before.
    let (mut plain, _, _) = runtime(auto_started(), false, true, size);
    plain.update(|capsule, _| capsule.expire_panel());
    assert!(!plain.state.is_shown());
}

#[test]
fn auto_started_panel_announces_and_scrolls_long_research_only_on_the_visible_window() {
    let _lab = LabGuard::enable();
    let shared = super::State::default();
    let controller = test_controller();
    let generation = controller.generation();
    let owner = controller.owner();
    shared.install(controller.clone(), "research-meeting", generation);
    let panel_size = auto_started_window_size();
    let (mut panel, _, _) = runtime(auto_started(), false, true, panel_size);
    let research = shared.clone();
    panel.update(move |capsule, _| capsule.research = research);
    let (mut pill, _, _) = runtime(live_recording(), false, true, research_size());
    let research = shared.clone();
    pill.update(move |capsule, tx| {
        capsule.research = research;
        capsule.close();
        capsule.stir(tx);
    });
    frame_n(&mut pill, 8);

    let answer = (0..30)
        .map(|index| format!("Line {index}: the streamed answer keeps going."))
        .collect::<Vec<_>>()
        .join("\n");
    deliver(
        &mut pill,
        &mut panel,
        &CardUpdate {
            owner,
            generation,
            card: Some(Card {
                save: crate::meeting::research::SaveState::Ready,
                question: None,
                status: CardStatus::Working {
                    progress: Progress::WritingAnswer,
                    answer: answer.clone(),
                },
            }),
        },
    );
    frame_n(&mut panel, 60);
    assert_eq!(panel.scroll_pinned("research-answer-scroll"), Some(true));
    assert_eq!(panel.scroll_at_bottom("research-answer-scroll"), Some(true));

    let question = "What did we decide about pricing and renewal?";
    deliver(
        &mut pill,
        &mut panel,
        &CardUpdate {
            owner,
            generation,
            card: Some(Card {
                save: crate::meeting::research::SaveState::Ready,
                question: Some(question.into()),
                status: CardStatus::Working {
                    progress: Progress::WritingAnswer,
                    answer: answer.clone(),
                },
            }),
        },
    );
    frame_n(&mut panel, 4);
    let announced = a11y_status_names(&panel, "Question:");
    assert_eq!(announced.len(), 1, "{announced:?}");
    assert!(
        announced[0].0.contains(question)
            && announced[0].1.iter().any(|state| state == "live-polite"),
        "{announced:?}"
    );
    assert!(
        a11y_status_names(&pill, "Question:").is_empty(),
        "the hidden pill must not announce the panel's resolved question"
    );

    deliver(
        &mut pill,
        &mut panel,
        &CardUpdate {
            owner,
            generation,
            card: Some(Card {
                save: crate::meeting::research::SaveState::Ready,
                question: Some(question.into()),
                status: CardStatus::Complete {
                    answer: answer.clone(),
                    model: None,
                    sources: Vec::new(),
                },
            }),
        },
    );
    frame_n(&mut panel, 60);
    assert_eq!(panel.scroll_pinned("research-answer-scroll"), Some(false));
    assert_eq!(
        panel.scroll_at_bottom("research-answer-scroll"),
        Some(false)
    );
    let scroll = rect(&panel, "research-answer-scroll");
    let answer_rect = rect(&panel, "research-answer");
    assert!(
        answer_rect[1] >= scroll[1] - 0.5,
        "completion starts the card at the top: answer {answer_rect:?} in {scroll:?}"
    );
    let ready = a11y_status_names(&panel, "Answer ready");
    assert_eq!(ready.len(), 1, "{ready:?}");
    assert!(
        ready[0].1.iter().any(|state| state == "live-polite"),
        "{ready:?}"
    );
    assert!(
        a11y_status_names(&pill, "Answer ready").is_empty(),
        "the hidden pill must not announce completion"
    );
    assert!(shared.card().is_some_and(|card| card.is_complete()));
}

#[test]
fn auto_started_research_save_owns_the_one_accent_without_a_body_primary() {
    let _lab = LabGuard::enable();
    let shared = super::State::default();
    let controller = test_controller();
    let generation = controller.generation();
    let owner = controller.owner();
    shared.install(controller.clone(), "research-meeting", generation);
    let (mut panel, _, _) = runtime(auto_started(), false, true, auto_started_window_size());
    let research = shared.clone();
    panel.update(move |capsule, tx| {
        capsule.research = research;
        capsule.stir(tx);
    });
    apply_card(
        &mut panel,
        &CardUpdate {
            owner,
            generation,
            card: Some(Card {
                save: crate::meeting::research::SaveState::Ready,
                question: Some("Save this?".into()),
                status: CardStatus::Complete {
                    answer: "Yes.".into(),
                    model: None,
                    sources: Vec::new(),
                },
            }),
        },
    );
    let kit = rune_theme_opencode::kit(true);
    assert_eq!(element(&panel, "research-save").fill, kit.c.bg_contrast);
    assert_ne!(element(&panel, "stop").fill, kit.c.bg_contrast);
    assert_ne!(element(&panel, "close-box").fill, kit.c.bg_contrast);
}

#[test]
fn panel_ownership_hides_the_recording_and_card_only_pill_until_it_leaves() {
    let _lab = LabGuard::enable();
    let mut model = PillModel::default();
    model.apply(
        &ControllerEvent::RecordingStarted {
            id: "research-meeting".into(),
            title: "Design sync".into(),
            automatic: true,
            app: "Zoom".into(),
            application: None,
        },
        std::time::Instant::now(),
    );
    assert!(
        model
            .visible(false, true)
            .expect("card-only pill")
            .card_only(),
        "with the indicator off the card alone would show"
    );
    assert!(
        !model
            .visible(true, true)
            .expect("recording pill")
            .card_only()
    );
    model.set_panel_showing(true);
    assert!(
        model.visible(false, true).is_none(),
        "the AutoStarted panel owns the corner, so no card-only pill window may open over it"
    );
    assert!(
        model.visible(true, true).is_none(),
        "the panel surface also yields no second recording window"
    );
    model.set_panel_showing(false);
    assert!(
        model
            .visible(false, true)
            .expect("card-only returns")
            .card_only()
    );
    assert!(!model.visible(true, true).expect("pill returns").card_only());
}

#[test]
fn auto_started_card_only_panel_releases_the_corner_only_after_it_is_gone() {
    let _lab = LabGuard::enable();
    let shared = super::State::default();
    let controller = test_controller();
    let generation = controller.generation();
    let owner = controller.owner();
    shared.install(controller.clone(), "research-meeting", generation);
    let (mut panel, _, _) = runtime(auto_started(), false, true, auto_started_window_size());
    let hidden = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let sink = hidden.clone();
    let research = shared.clone();
    panel.update(move |capsule, tx| {
        capsule.research = research;
        capsule.panel_hidden = Some(Arc::new(move || {
            sink.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        }));
        capsule.stir(tx);
    });
    apply_card(
        &mut panel,
        &CardUpdate {
            owner,
            generation,
            card: Some(Card {
                save: crate::meeting::research::SaveState::Ready,
                question: Some("Stay visible?".into()),
                status: working(),
            }),
        },
    );
    panel.update(|capsule, _| capsule.expire_panel());
    frame_n(&mut panel, 4);
    assert!(panel.state.card_only);
    panel.update(|capsule, _| capsule.close());
    assert!(!panel.state.is_shown());
    assert_eq!(
        hidden.load(std::sync::atomic::Ordering::SeqCst),
        0,
        "the pill must not return while the panel surface is still fading"
    );
    frame_n(&mut panel, 40);
    assert_eq!(
        hidden.load(std::sync::atomic::Ordering::SeqCst),
        1,
        "the corner is released once the panel window has hidden"
    );

    // Clearing the shared card from a card-only automatic notice closes that
    // panel instead of leaving a blank window.
    let shared = super::State::default();
    let controller = test_controller();
    let generation = controller.generation();
    let owner = controller.owner();
    shared.install(controller.clone(), "research-meeting", generation);
    let (mut panel, _, _) = runtime(auto_started(), false, true, auto_started_window_size());
    let research = shared.clone();
    panel.update(move |capsule, tx| {
        capsule.research = research;
        capsule.stir(tx);
    });
    apply_card(
        &mut panel,
        &CardUpdate {
            owner,
            generation,
            card: Some(Card {
                save: crate::meeting::research::SaveState::Ready,
                question: Some("Wait?".into()),
                status: working(),
            }),
        },
    );
    panel.update(|capsule, _| capsule.expire_panel());
    frame_n(&mut panel, 4);
    assert!(panel.state.card_only);
    panel.update(|capsule, tx| {
        capsule.research.set_card(None);
        assert!(capsule.close_card_only_without_card(tx));
    });
    assert!(!panel.state.is_shown());
}

#[test]
fn reminder_panel_while_recording_stacks_research_and_keeps_actions_usable() {
    let _lab = LabGuard::enable();
    let _recording = crate::meeting::active::test_recording();
    let shared = super::State::default();
    let controller = test_controller();
    let generation = controller.generation();
    let owner = controller.owner();
    shared.install(controller.clone(), "research-meeting", generation);
    let size = reminder_window_size();
    assert!(size.1 >= 64.0 + RESEARCH_WINDOW_EXTRA - 0.5, "{size:?}");
    let update = CardUpdate {
        owner,
        generation,
        card: Some(Card {
            save: crate::meeting::research::SaveState::Ready,
            question: Some("Still here?".into()),
            status: working(),
        }),
    };
    let (mut panel, commands, _) = runtime(call_ended(), false, true, size);
    let research = shared.clone();
    panel.update(move |capsule, tx| {
        capsule.research = research;
        capsule.stir(tx);
    });
    frame_n(&mut panel, 2);
    apply_card(&mut panel, &update);
    let research = shared.clone();
    panel.update(move |capsule, tx| {
        capsule.research = research;
        capsule.show(
            Kind::Reminder {
                meeting: reminder_meeting(),
                automatic: false,
            },
            Default::default(),
            anchor(MeetingIndicatorCorner::TopRight),
            None,
            tx,
        );
    });
    frame_n(&mut panel, 8);
    assert!(matches!(panel.state.state, State::Reminder { .. }));
    assert!(
        shared.card().is_some(),
        "a reminder during an active recording must preserve research"
    );
    let body = rect(&panel, "pill");
    let card = rect(&panel, "research-card");
    assert!(
        disjoint_vertical(card, body),
        "card {card:?} vs body {body:?}"
    );
    assert_inside(card, [0., 0., size.0, size.1], "research card");
    for key in ["not-now", "record"] {
        let action = element(&panel, key);
        assert_eq!(action.role, "button", "{key}");
        assert!(action.focusable, "{key}");
        assert_inside(action.rect, body, key);
    }
    assert_eq!(element(&panel, "research-question-row").role, "heading");
    assert!(element(&panel, "research-close").focusable);
    tap(&mut panel, "research-close");
    frame_n(&mut panel, 4);
    assert!(panel.state.research.card().is_none());
    assert!(matches!(panel.state.state, State::Reminder { .. }));
    tap(&mut panel, "not-now");
    assert!(matches!(
        commands.try_recv(),
        Ok(crate::meeting::watcher::ControllerCommand::DismissReminder(
            _
        ))
    ));
}

#[test]
fn offer_panel_while_recording_stacks_research_and_keeps_its_actions() {
    let _lab = LabGuard::enable();
    let _recording = crate::meeting::active::test_recording();
    let shared = super::State::default();
    let controller = test_controller();
    let generation = controller.generation();
    let owner = controller.owner();
    shared.install(controller.clone(), "research-meeting", generation);
    let kind = Kind::Offer(OfferId::next(), candidate());
    let size = super::super::offer_surface::Presentation::for_kind(&kind, false).window();
    let update = CardUpdate {
        owner,
        generation,
        card: Some(Card {
            save: crate::meeting::research::SaveState::Ready,
            question: Some("Offer question?".into()),
            status: working(),
        }),
    };
    let (mut panel, commands, _) = runtime(call_ended(), false, true, size);
    let research = shared.clone();
    panel.update(move |capsule, tx| {
        capsule.research = research;
        capsule.stir(tx);
    });
    frame_n(&mut panel, 2);
    apply_card(&mut panel, &update);
    let research = shared.clone();
    panel.update(move |capsule, tx| {
        capsule.research = research;
        let presentation = super::super::offer_surface::Presentation::for_kind(&kind, false);
        capsule.presentation = super::super::offer_surface::Presentation::for_kind(&kind, false);
        capsule.show(
            kind,
            presentation,
            anchor(MeetingIndicatorCorner::TopRight),
            None,
            tx,
        );
    });
    frame_n(&mut panel, 8);
    assert!(matches!(panel.state.state, State::Offer { .. }));
    assert!(
        shared.card().is_some(),
        "an offer during an active recording must preserve research"
    );
    let body = rect(&panel, "pill");
    let card = rect(&panel, "research-card");
    assert!(
        disjoint_vertical(card, body),
        "card {card:?} vs body {body:?}"
    );
    assert_inside(body, [0., 0., size.0, size.1], "offer body");
    assert_inside(card, [0., 0., size.0, size.1], "research card");
    for key in ["offer-more", "not-now", "record"] {
        let action = element(&panel, key);
        assert_eq!(action.role, "button", "{key}");
        assert!(action.focusable, "{key}");
        assert_inside(action.rect, body, key);
    }
    assert_eq!(element(&panel, "research-question-row").role, "heading");
    assert!(element(&panel, "research-close").focusable);
    tap(&mut panel, "research-close");
    frame_n(&mut panel, 4);
    assert!(panel.state.research.card().is_none());
    assert!(matches!(panel.state.state, State::Offer { .. }));
    tap(&mut panel, "not-now");
    assert!(matches!(
        commands.try_recv(),
        Ok(crate::meeting::watcher::ControllerCommand::Dismiss)
    ));
}
