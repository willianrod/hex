//! Two-window research card behavior: the pill and panel share one card state,
//! but only the window currently drawing the card may announce and scroll,
//! and a panel shown during an active recording must preserve shared research.

use rune::Runtime;

use super::super::metrics::call_ended_window_size;
use super::super::tests::runtime;
use super::super::{Capsule, Kind, State};
use super::test_support::{frame_n, live_recording, research_size, test_controller, working};
use crate::meeting::research::{Card, CardStatus, CardUpdate, LabGuard, Progress};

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

#[test]
fn auto_started_panel_preserves_shared_research_for_a_card_only_recording() {
    let _lab = LabGuard::enable();
    let shared = super::State::default();
    let controller = test_controller();
    let generation = controller.generation();
    let owner = controller.owner();
    shared.install(controller.clone(), "research-meeting", generation);

    // Show recording indicator off: the pill is only the research card.
    let mut pill = shared_capsule(live_recording(), research_size(), &shared);
    let working_update = CardUpdate {
        owner,
        generation,
        card: Some(Card {
            save: crate::meeting::research::SaveState::Ready,
            question: Some("Still researching?".into()),
            status: working(),
        }),
    };
    let update = working_update.clone();
    pill.update(move |capsule, tx| {
        assert!(capsule.apply_research_card_tx(&update, Some(tx)));
        capsule.card_only = true;
        capsule.stir(tx);
    });
    frame_n(&mut pill, 8);
    assert!(pill.find("research-card").is_some());

    // RecordingStarted automatic with the indicator off shows AutoStarted in
    // the panel while the recording and its research continue.
    let mut panel = shared_capsule(call_ended(), call_ended_window_size(), &shared);
    panel.update(|capsule, tx| {
        let anchor = crate::rune_ui::meeting_capsules::screen::Anchor {
            corner: capsule.corner,
            display: capsule.display.clone(),
        };
        capsule.show(
            Kind::AutoStarted {
                title: "Design sync".into(),
                app: "Zoom".into(),
                application: None,
            },
            Default::default(),
            anchor,
            None,
            tx,
        );
    });
    frame_n(&mut panel, 8);
    assert!(matches!(panel.state.state, State::AutoStarted { .. }));
    assert!(
        shared.card().is_some(),
        "AutoStarted must not clear the shared research card"
    );
    assert!(
        shared.has_controller(),
        "AutoStarted must not tear down the shared research controller"
    );
    frame_n(&mut pill, 8);
    assert!(
        pill.find("research-card").is_some(),
        "the card-only recording pill keeps drawing shared research"
    );

    let complete_update = CardUpdate {
        owner,
        generation,
        card: Some(Card {
            save: crate::meeting::research::SaveState::Ready,
            question: Some("Still researching?".into()),
            status: CardStatus::Complete {
                answer: "Yes, the answer arrived.".into(),
                model: None,
                sources: Vec::new(),
            },
        }),
    };
    pill.update(move |capsule, tx| {
        assert!(capsule.apply_research_card_tx(&complete_update, Some(tx)));
        capsule.stir(tx);
    });
    frame_n(&mut pill, 8);
    assert_eq!(
        element(&pill, "research-answer").text.as_deref(),
        Some("Yes, the answer arrived.")
    );
}
