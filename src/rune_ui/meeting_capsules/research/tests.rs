use std::sync::Arc;
use std::time::{Duration, Instant};

use rune::Runtime;

use super::super::metrics::{
    CARD_PAD, MENU_BAR, RESEARCH_ANSWER_MAX_HEIGHT, RESEARCH_CARD_MAX_HEIGHT,
    RESEARCH_WINDOW_EXTRA, WINDOW_MARGIN, WindowLabs, call_ended_window_size,
    research_only_window_size,
};
use super::super::recording_switches;
use super::super::tests::runtime;
use super::super::{Capsule, Kind, Recording, State};
use super::test_support::{
    English, LANGUAGES, frame_n, live_recording, research_size, tap, test_controller, working,
};
use crate::app_settings::MeetingIndicatorCorner;
use crate::meeting::research::{Card, CardStatus, CardUpdate, Failure, LabGuard};

fn window_size(research: bool) -> (f32, f32) {
    recording_switches::fixed_window_with(
        0.0,
        WindowLabs {
            radar: false,
            research,
        },
    )
}

fn base_size() -> (f32, f32) {
    window_size(false)
}

fn card_rect(rt: &Runtime<Capsule>) -> [f32; 4] {
    rt.elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some("research-card"))
        .map(|element| element.rect)
        .expect("research card drawn")
}

#[test]
fn live_transcript_is_read_only_when_the_indicator_or_research_lab_needs_it() {
    assert!(!super::reads_live_transcript(false, false));
    assert!(super::reads_live_transcript(false, true));
    assert!(super::reads_live_transcript(true, false));
    assert!(super::reads_live_transcript(true, true));
}

#[test]
fn a_research_card_shows_question_working_state_and_named_close_control() {
    let _lab = LabGuard::enable();
    let (mut rt, _, _) = runtime(live_recording(), false, true, research_size());
    rt.update(|capsule, _| {
        capsule.research.set_card(Some(Card {
            save: crate::meeting::research::SaveState::Ready,
            question: Some("What did we decide about pricing?".into()),
            status: working(),
        }));
    });
    frame_n(&mut rt, 8);
    assert!(rt.find("research-card").is_some());
    assert!(rt.find("research-question").is_some());
    assert!(rt.find("research-working").is_some());
    let elements = rt.elements();
    let question = elements
        .iter()
        .find(|element| element.key.as_deref() == Some("research-question"))
        .unwrap();
    assert_eq!(
        question.text.as_deref(),
        Some("What did we decide about pricing?")
    );
    let heading = elements
        .iter()
        .find(|element| element.key.as_deref() == Some("research-question-row"))
        .unwrap();
    assert_eq!(heading.role, "heading");
    assert_eq!(
        heading.accessible_name.as_deref(),
        Some("What did we decide about pricing?")
    );
    let status = elements
        .iter()
        .find(|element| element.key.as_deref() == Some("research-status"))
        .unwrap();
    assert_eq!(status.role, "status");
    assert_eq!(
        status.accessible_name.as_deref(),
        Some("Checking the meeting and workspace…")
    );
    let close = elements
        .iter()
        .find(|element| element.key.as_deref() == Some("research-close"))
        .unwrap();
    assert_eq!(close.role, "button");
    assert_eq!(close.accessible_name.as_deref(), Some("Close"));
    assert!(close.focusable);
    let copy = elements
        .iter()
        .find(|element| element.key.as_deref() == Some("research-copy"))
        .unwrap();
    assert_eq!(copy.role, "button");
    assert_eq!(copy.accessible_name.as_deref(), Some("Copy"));
    assert!(copy.disabled, "Copy waits until the answer completes");
    let save = elements
        .iter()
        .find(|element| element.key.as_deref() == Some("research-save"))
        .unwrap();
    assert_eq!(save.role, "button");
    assert_eq!(save.accessible_name.as_deref(), Some("Save"));
    assert!(save.disabled, "Save waits until the answer completes");

    tap(&mut rt, "research-close");
    assert!(rt.state.research.card().is_none());
    assert!(rt.find("research-card").is_none());
}

#[test]
fn a_long_answer_scrolls_inside_a_bounded_card_in_every_corner() {
    let _lab = LabGuard::enable();
    let answer = (0..40)
        .map(|index| format!("Line {index}: the answer continues with details."))
        .collect::<Vec<_>>()
        .join("\n");
    let size = research_size();
    for corner in [
        MeetingIndicatorCorner::TopLeft,
        MeetingIndicatorCorner::TopRight,
        MeetingIndicatorCorner::BottomLeft,
        MeetingIndicatorCorner::BottomRight,
    ] {
        let (mut rt, _, _) = runtime(live_recording(), false, true, size);
        rt.update(|capsule, _| {
            capsule.corner = corner;
            capsule.research.set_card(Some(Card {
                save: crate::meeting::research::SaveState::Ready,
                question: Some("What is the full plan?".into()),
                status: CardStatus::Complete {
                    answer: answer.clone(),
                    sources: Vec::new(),
                    model: None,
                },
            }));
        });
        frame_n(&mut rt, 120);
        let rect = card_rect(&rt);
        assert!(
            rect[0] >= -0.5
                && rect[1] >= -0.5
                && rect[0] + rect[2] <= size.0 + 0.5
                && rect[1] + rect[3] <= size.1 + 0.5,
            "{corner:?}: card {rect:?} outside {size:?}"
        );
        assert!(
            rect[3] <= RESEARCH_CARD_MAX_HEIGHT + 1.0,
            "{corner:?}: card {rect:?} exceeds bound"
        );
        let elements = rt.elements();
        let scroll = elements
            .iter()
            .find(|element| element.key.as_deref() == Some("research-answer-scroll"))
            .unwrap();
        assert!(
            scroll.rect[3] <= RESEARCH_ANSWER_MAX_HEIGHT + 1.0,
            "{corner:?}: answer viewport {:?}",
            scroll.rect
        );
        let answer_el = elements
            .iter()
            .find(|element| element.key.as_deref() == Some("research-answer"))
            .unwrap();
        assert_eq!(answer_el.text.as_deref(), Some(answer.as_str()));
        let pill = elements
            .iter()
            .find(|element| element.key.as_deref() == Some("pill"))
            .unwrap();
        let p = pill.rect;
        let disjoint = rect[1] + rect[3] <= p[1] + 0.5 || p[1] + p[3] <= rect[1] + 0.5;
        assert!(disjoint, "{corner:?}: card {rect:?} overlaps pill {p:?}");
    }
}

#[test]
fn failure_card_shows_clear_message_and_nothing_renders_when_lab_is_off() {
    let _lab = LabGuard::enable();
    let (mut rt, _, _) = runtime(live_recording(), false, true, research_size());
    rt.update(|capsule, _| {
        capsule.research.set_card(Some(Card {
            save: crate::meeting::research::SaveState::Ready,
            question: Some("Why is it down?".into()),
            status: CardStatus::Failed(Failure::NotRunning),
        }));
    });
    frame_n(&mut rt, 8);
    let elements = rt.elements();
    let question = elements
        .iter()
        .find(|element| element.key.as_deref() == Some("research-question"))
        .unwrap();
    assert_eq!(question.text.as_deref(), Some("Why is it down?"));
    let error = elements
        .iter()
        .find(|element| element.key.as_deref() == Some("research-error"))
        .unwrap();
    assert_eq!(
        error.text.as_deref(),
        Some(
            "OpenCode isn't running. Open it, then say your phrase or press your shortcut again to retry."
        )
    );
    let card = card_rect(&rt);
    let buttons: Vec<&str> = elements
        .iter()
        .filter(|element| {
            element.role == "button"
                && element.rect[0] >= card[0] - 0.5
                && element.rect[1] >= card[1] - 0.5
                && element.rect[0] + element.rect[2] <= card[0] + card[2] + 0.5
                && element.rect[1] + element.rect[3] <= card[1] + card[3] + 0.5
        })
        .filter_map(|element| element.key.as_deref())
        .collect();
    assert_eq!(
        buttons,
        vec!["research-close", "research-copy", "research-save"],
        "Close and disabled Copy and Save are the actions"
    );
    assert!(rt.find("research-copy").is_some());
    assert!(rt.find("research-save").is_some());

    // The same card state draws nothing while the lab gate is off.
    drop(_lab);
    let (mut rt_off, _, _) = runtime(live_recording(), false, true, research_size());
    rt_off.update(|capsule, _| {
        capsule.research.set_card(Some(Card {
            save: crate::meeting::research::SaveState::Ready,
            question: Some("Should stay hidden".into()),
            status: working(),
        }));
    });
    frame_n(&mut rt_off, 8);
    assert!(rt_off.find("research-card").is_none());
}

#[test]
fn card_header_falls_back_to_neutral_research_for_every_state() {
    let _lab = LabGuard::enable();
    let size = research_size();
    let (mut rt, _, _) = runtime(live_recording(), false, true, size);
    let header = |rt: &Runtime<Capsule>| {
        rt.elements()
            .into_iter()
            .find(|element| element.key.as_deref() == Some("research-question"))
            .and_then(|element| element.text)
    };
    let status_label = |rt: &Runtime<Capsule>| {
        rt.elements()
            .into_iter()
            .find(|element| element.key.as_deref() == Some("research-status"))
            .and_then(|element| element.accessible_name)
    };
    rt.update(|capsule, _| {
        capsule.research.set_card(Some(Card {
            save: crate::meeting::research::SaveState::Ready,
            question: None,
            status: working(),
        }));
    });
    frame_n(&mut rt, 8);
    assert_eq!(header(&rt).as_deref(), Some("Research"));
    assert_eq!(
        status_label(&rt).as_deref(),
        Some("Checking the meeting and workspace…"),
        "neutral header leaves the specific progress line as the announcement"
    );

    rt.update(|capsule, _| {
        capsule.research.set_card(Some(Card {
            save: crate::meeting::research::SaveState::Ready,
            question: None,
            status: CardStatus::Complete {
                answer: "The answer.".into(),
                sources: Vec::new(),
                model: None,
            },
        }));
    });
    frame_n(&mut rt, 4);
    assert_eq!(header(&rt).as_deref(), Some("Research"));
    assert_eq!(status_label(&rt), None, "completed answers are not status");
    assert_eq!(
        rt.elements()
            .into_iter()
            .find(|element| element.key.as_deref() == Some("research-answer"))
            .and_then(|element| element.text)
            .as_deref(),
        Some("The answer.")
    );

    rt.update(|capsule, _| {
        capsule.research.set_card(Some(Card {
            save: crate::meeting::research::SaveState::Ready,
            question: None,
            status: CardStatus::Failed(Failure::NotRunning),
        }));
    });
    frame_n(&mut rt, 4);
    assert_eq!(header(&rt).as_deref(), Some("Research"));
    assert_eq!(
        status_label(&rt).as_deref(),
        Some(
            "OpenCode isn't running. Open it, then say your phrase or press your shortcut again to retry."
        )
    );

    rt.update(|capsule, _| {
        capsule.research.set_card(Some(Card {
            save: crate::meeting::research::SaveState::Ready,
            question: Some("What is the plan?".into()),
            status: CardStatus::Complete {
                answer: "The answer.".into(),
                sources: Vec::new(),
                model: None,
            },
        }));
    });
    frame_n(&mut rt, 4);
    assert_eq!(header(&rt).as_deref(), Some("What is the plan?"));
}

#[test]
fn old_card_callbacks_are_ignored_after_stopping_or_leaving_recording() {
    let _lab = LabGuard::enable();
    let size = research_size();
    let (mut rt, _, _) = runtime(live_recording(), false, true, size);
    let controller = test_controller();
    let generation = controller.generation();
    let owner = controller.owner();
    rt.update(move |capsule, _| {
        capsule
            .research
            .install(controller.clone(), "research-meeting", generation);
        capsule.research.set_card(Some(Card {
            save: crate::meeting::research::SaveState::Ready,
            question: Some("Old".into()),
            status: working(),
        }));
    });
    frame_n(&mut rt, 2);
    assert!(rt.find("research-card").is_some());
    rt.update(move |capsule, tx| {
        assert!(capsule.apply_research_card(&CardUpdate {
            owner,
            generation: generation + 1,
            card: Some(Card {
                save: crate::meeting::research::SaveState::Ready,
                question: Some("Live".into()),
                status: working(),
            }),
        }));
        capsule.mark_stopping();
        assert!(
            capsule.research.card().is_none(),
            "stopping clears immediately"
        );
        assert!(!capsule.apply_research_card(&CardUpdate {
            owner,
            generation: generation + 2,
            card: Some(Card {
                save: crate::meeting::research::SaveState::Ready,
                question: Some("Late".into()),
                status: CardStatus::Complete {
                    answer: "Stale answer".into(),
                    sources: Vec::new(),
                    model: None,
                },
            }),
        }));
        assert!(capsule.research.card().is_none());
        capsule.capture_stopped();
        assert!(!capsule.apply_research_card(&CardUpdate {
            owner,
            generation: generation + 3,
            card: Some(Card {
                save: crate::meeting::research::SaveState::Ready,
                question: Some("Later".into()),
                status: working(),
            }),
        }));
        assert!(capsule.research.card().is_none());
        capsule.stir(tx);
    });
    frame_n(&mut rt, 8);
    assert!(rt.find("research-card").is_none());
}

#[test]
fn research_card_and_work_survive_call_ended_hide_and_keep_recording() {
    let _lab = LabGuard::enable();
    let size = research_size();
    let (mut rt, _, _) = runtime(live_recording(), false, true, size);
    let controller = test_controller();
    let generation = controller.generation();
    let owner = controller.owner();
    rt.update(move |capsule, tx| {
        capsule
            .research
            .install(controller.clone(), "research-meeting", generation);
        assert!(capsule.apply_research_card(&CardUpdate {
            owner,
            generation,
            card: Some(Card {
                save: crate::meeting::research::SaveState::Ready,
                question: Some("Still recording?".into()),
                status: working(),
            }),
        }));
        // The call-ended prompt hides the pill; research must survive.
        capsule.close();
        capsule.stir(tx);
    });
    assert!(
        rt.state.research.card().is_some(),
        "call-ended hide must not clear the research card"
    );
    assert!(
        rt.state.research.has_controller(),
        "call-ended hide must not halt the controller"
    );
    // A completion arriving while hidden still lands.
    rt.update(|capsule, _| {
        assert!(capsule.apply_research_card(&CardUpdate {
            owner,
            generation: generation + 1,
            card: Some(Card {
                save: crate::meeting::research::SaveState::Ready,
                question: Some("Still recording?".into()),
                status: CardStatus::Complete {
                    answer: "Yes, still here.".into(),
                    sources: Vec::new(),
                    model: None,
                },
            }),
        }));
    });
    // Keep recording / CallEndedWithdrawn restores the same recording pill.
    rt.update(|capsule, tx| {
        let recording = Recording {
            id: "research-meeting".into(),
            title: "Design sync".into(),
            started: Instant::now() - Duration::from_secs(30),
            automatic: false,
            warning: None,
        };
        let anchor = crate::rune_ui::meeting_capsules::screen::Anchor {
            corner: capsule.corner,
            display: capsule.display.clone(),
        };
        capsule.start_recording(recording, anchor, tx);
    });
    frame_n(&mut rt, 8);
    assert!(
        rt.find("research-card").is_some(),
        "the card returns with the pill after Keep recording"
    );
    assert!(rt.state.research.card().is_some());
    // Only an actual stop clears it.
    rt.update(|capsule, _| capsule.mark_stopping());
    assert!(rt.state.research.card().is_none());
    assert!(!rt.state.research.has_controller());
}

#[test]
fn close_and_new_trigger_reject_stale_completion_updates() {
    let _lab = LabGuard::enable();
    let size = research_size();
    let (mut rt, _, _) = runtime(live_recording(), false, true, size);
    let controller = test_controller();
    let generation = controller.generation();
    let owner = controller.owner();
    rt.update(move |capsule, _| {
        capsule
            .research
            .install(controller.clone(), "research-meeting", generation);
        capsule.research.set_card(Some(Card {
            save: crate::meeting::research::SaveState::Ready,
            question: Some("Old".into()),
            status: working(),
        }));
    });

    // Close invalidates a completion that was already on its way.
    rt.update(|capsule, tx| capsule.dismiss_research(tx));
    assert!(rt.state.research.card().is_none());
    let closed_generation = rt.state.research.generation();
    assert!(closed_generation > generation);
    rt.update(move |capsule, _| {
        assert!(!capsule.apply_research_card(&CardUpdate {
            owner,
            generation,
            card: Some(Card {
                save: crate::meeting::research::SaveState::Ready,
                question: Some("Old".into()),
                status: CardStatus::Complete {
                    answer: "Too late".into(),
                    sources: Vec::new(),
                    model: None,
                },
            }),
        }));
        assert!(capsule.research.card().is_none());
    });

    // A new trigger's Working card is not overwritten by an older completion.
    rt.update(move |capsule, _| {
        let new_generation = closed_generation + 2;
        assert!(capsule.apply_research_card(&CardUpdate {
            owner,
            generation: new_generation,
            card: Some(Card {
                save: crate::meeting::research::SaveState::Ready,
                question: Some("New".into()),
                status: working(),
            }),
        }));
        assert!(!capsule.apply_research_card(&CardUpdate {
            owner,
            generation: closed_generation + 1,
            card: Some(Card {
                save: crate::meeting::research::SaveState::Ready,
                question: Some("Old".into()),
                status: CardStatus::Complete {
                    answer: "Stale".into(),
                    sources: Vec::new(),
                    model: None,
                },
            }),
        }));
        let card = capsule.research.card().unwrap();
        let card = &card;
        assert_eq!(card.question.as_deref(), Some("New"));
        assert!(matches!(card.status, CardStatus::Working { .. }));
    });
}

#[test]
fn escape_closes_the_focused_research_card_without_closing_the_recording() {
    let _lab = LabGuard::enable();
    let size = research_size();
    let (mut rt, _, _) = runtime(live_recording(), false, true, size);
    rt.on_key = Some(super::overlay_key);
    rt.update(|capsule, _| {
        capsule.research.set_card(Some(Card {
            save: crate::meeting::research::SaveState::Ready,
            question: Some("Close me?".into()),
            status: working(),
        }));
    });
    frame_n(&mut rt, 8);
    assert!(rt.find("research-card").is_some());
    rt.key(rune::KeyEvent {
        key: rune::Key::Escape,
        mods: rune::Mods::default(),
    });
    frame_n(&mut rt, 2);
    assert!(rt.state.research.card().is_none());
    assert!(rt.find("research-card").is_none());
    assert!(
        matches!(
            rt.state.state,
            crate::rune_ui::meeting_capsules::State::Recording { .. }
        ),
        "Escape dismisses the card, not the recording capsule"
    );

    // Escape with no card leaves the recording capsule alone.
    rt.key(rune::KeyEvent {
        key: rune::Key::Escape,
        mods: rune::Mods::default(),
    });
    frame_n(&mut rt, 2);
    assert!(matches!(
        rt.state.state,
        crate::rune_ui::meeting_capsules::State::Recording { .. }
    ));
}

#[test]
fn research_card_inherits_capsule_capture_exclusion_and_overlays_opt_in() {
    #[cfg(hex_capture)]
    {
        let previous = crate::capture_host::own_windows_recorded();
        crate::capture_host::record_own_windows(false);
        assert!(super::super::capsule_exclude_from_capture());
        crate::capture_host::record_own_windows(true);
        assert!(!super::super::capsule_exclude_from_capture());
        crate::capture_host::record_own_windows(previous);
    }
    #[cfg(not(hex_capture))]
    assert!(super::super::capsule_exclude_from_capture());

    let _lab = LabGuard::enable();
    let size = research_size();
    let (mut rt, _, _) = runtime(live_recording(), false, true, size);
    rt.update(|capsule, _| {
        capsule.research.set_card(Some(Card {
            save: crate::meeting::research::SaveState::Ready,
            question: Some("Private?".into()),
            status: working(),
        }));
    });
    frame_n(&mut rt, 8);
    assert!(
        rt.find("research-card").is_some(),
        "the card renders inside the recording capsule overlay"
    );
}

#[test]
fn stopping_the_recording_clears_the_card_and_the_window_has_room_for_it() {
    let _lab = LabGuard::enable();
    let base = base_size();
    let with_research = research_size();
    assert!(
        with_research.1 >= base.1 + super::super::metrics::RESEARCH_WINDOW_EXTRA - 0.5,
        "{with_research:?} vs {base:?}"
    );
    let (mut rt, _, _) = runtime(live_recording(), false, true, with_research);
    rt.update(|capsule, _| {
        capsule.research.set_card(Some(Card {
            save: crate::meeting::research::SaveState::Ready,
            question: Some("Temporary".into()),
            status: working(),
        }));
    });
    frame_n(&mut rt, 8);
    assert!(rt.find("research-card").is_some());
    rt.update(|capsule, _| capsule.capture_stopped());
    frame_n(&mut rt, 8);
    assert!(rt.state.research.card().is_none());
    assert!(rt.find("research-card").is_none());
}

#[test]
fn research_card_stays_visible_during_the_call_ended_notice() {
    let _lab = LabGuard::enable();
    let size = call_ended_window_size();
    assert!(size.1 >= 64.0 + RESEARCH_WINDOW_EXTRA - 0.5, "{size:?}");
    let (mut rt, _, _) = runtime(live_recording(), false, true, size);
    let controller = test_controller();
    let generation = controller.generation();
    let owner = controller.owner();
    rt.update(move |capsule, tx| {
        capsule
            .research
            .install(controller.clone(), "research-meeting", generation);
        assert!(capsule.apply_research_card(&CardUpdate {
            owner,
            generation,
            card: Some(Card {
                save: crate::meeting::research::SaveState::Ready,
                question: Some("Still here?".into()),
                status: working(),
            }),
        }));
        let anchor = crate::rune_ui::meeting_capsules::screen::Anchor {
            corner: capsule.corner,
            display: capsule.display.clone(),
        };
        capsule.show(
            Kind::CallEnded {
                app: "Zoom".into(),
                application: None,
                stops: None,
            },
            Default::default(),
            anchor,
            None,
            tx,
        );
    });
    frame_n(&mut rt, 8);
    assert!(matches!(rt.state.state, State::CallEnded { .. }));
    assert!(rt.state.research.card().is_some());
    assert!(rt.state.research.has_controller());
    assert!(rt.find("research-card").is_some());
    let rect = card_rect(&rt);
    assert!(
        rect[0] >= -0.5
            && rect[1] >= -0.5
            && rect[0] + rect[2] <= size.0 + 0.5
            && rect[1] + rect[3] <= size.1 + 0.5,
        "call-ended card {rect:?} outside {size:?}"
    );
}

#[test]
fn enabling_research_mid_recording_updates_the_window_for_the_card() {
    let base = base_size();
    let (mut rt, _, _) = runtime(live_recording(), false, true, base);
    let resizes = Arc::new(std::sync::Mutex::new(Vec::new()));
    let sink = resizes.clone();
    rt.update(move |capsule, _| {
        capsule.resize = Some(Arc::new(move |size| sink.lock().unwrap().push(size)));
    });
    let _lab = LabGuard::enable();
    rt.update(|capsule, _| capsule.fit_research_window());
    let sizes = resizes.lock().unwrap().clone();
    assert_eq!(sizes.last().copied(), Some(research_size()));
    assert!(sizes.last().unwrap().1 >= base.1 + RESEARCH_WINDOW_EXTRA - 0.5);
}

#[test]
fn research_card_appearing_mid_recording_grows_the_window() {
    let base = base_size();
    let (mut rt, _, _) = runtime(live_recording(), false, true, base);
    let resizes = Arc::new(std::sync::Mutex::new(Vec::new()));
    let sink = resizes.clone();
    let controller = test_controller();
    let generation = controller.generation();
    let owner = controller.owner();
    rt.update(move |capsule, _| {
        capsule.resize = Some(Arc::new(move |size| sink.lock().unwrap().push(size)));
        capsule
            .research
            .install(controller.clone(), "research-meeting", generation);
    });
    let _lab = LabGuard::enable();
    rt.update(move |capsule, _| {
        assert!(capsule.apply_research_card(&CardUpdate {
            owner,
            generation,
            card: Some(Card {
                save: crate::meeting::research::SaveState::Ready,
                question: Some("Mid-recording?".into()),
                status: working(),
            }),
        }));
    });
    assert_eq!(
        resizes.lock().unwrap().last().copied(),
        Some(research_size())
    );
}

#[test]
fn inherited_offer_recording_fits_the_research_card() {
    let _lab = LabGuard::enable();
    let (mut rt, _, _) = runtime(live_recording(), false, true, research_size());
    let resizes = Arc::new(std::sync::Mutex::new(Vec::new()));
    let sink = resizes.clone();
    rt.update(move |capsule, _| {
        capsule.presentation.inherit_for_test();
        capsule.resize = Some(Arc::new(move |size| sink.lock().unwrap().push(size)));
    });
    let offer_window = rt.state.presentation.window();
    rt.update(|capsule, _| capsule.fit_research_window());
    let expected = WindowLabs {
        radar: false,
        research: true,
    }
    .fit_inherited(offer_window);
    assert_eq!(resizes.lock().unwrap().last().copied(), Some(expected));
    assert!(expected.1 >= offer_window.1 + RESEARCH_WINDOW_EXTRA - 0.5);
}

const FAILURES: [Failure; 11] = [
    Failure::NotRunning,
    Failure::Outdated,
    Failure::SessionFailed,
    Failure::RequestFailed,
    Failure::WorkspaceUnavailable,
    Failure::ModelFailed,
    Failure::EmptyAnswer,
    Failure::TimedOut,
    Failure::SessionLost,
    Failure::ReadOnlyUnverified,
    Failure::Cancelled,
];

#[test]
fn long_question_and_answer_tokens_wrap_inside_the_card_in_every_corner() {
    let _lab = LabGuard::enable();
    let question = "What does /srv/projects/hex/docs/meeting-research-guide.md and https://example.com/docs/meeting-research/answer-card/section/workspace-permissions?source=transcript#answer say?";
    let answer = format!(
        "Read /srv/projects/hex/docs/meeting-research-guide.md and \
         https://example.com/docs/meeting-research/answer-card/section/workspace-permissions?source=transcript#answer.\n\n{}",
        "The answer continues with details. ".repeat(12)
    );
    let size = research_size();
    for corner in [
        MeetingIndicatorCorner::TopLeft,
        MeetingIndicatorCorner::TopRight,
        MeetingIndicatorCorner::BottomLeft,
        MeetingIndicatorCorner::BottomRight,
    ] {
        let (mut rt, _, _) = runtime(live_recording(), false, true, size);
        rt.update(|capsule, _| {
            capsule.corner = corner;
            capsule.research.set_card(Some(Card {
                save: crate::meeting::research::SaveState::Ready,
                question: Some(question.into()),
                status: CardStatus::Complete {
                    answer: answer.clone(),
                    sources: Vec::new(),
                    model: None,
                },
            }));
        });
        frame_n(&mut rt, 12);
        let card = card_rect(&rt);
        let elements = rt.elements();
        let inner_right = card[0] + card[2] - CARD_PAD + 0.5;
        let inner_width = card[2] - 2.0 * CARD_PAD + 0.5;
        for key in ["research-question", "research-answer"] {
            let element = elements
                .iter()
                .find(|element| element.key.as_deref() == Some(key))
                .unwrap_or_else(|| panic!("{corner:?}: missing {key}"));
            assert!(
                element.rect[0] >= card[0] + CARD_PAD - 0.5
                    && element.rect[0] + element.rect[2] <= inner_right,
                "{corner:?}: {key} rect {:?} exceeds card {card:?}",
                element.rect
            );
            let text_size = element.text_size.expect("text laid out");
            assert!(
                text_size[0] <= inner_width,
                "{corner:?}: {key} text width {} exceeds {inner_width}",
                text_size[0]
            );
        }
        let scroll = elements
            .iter()
            .find(|element| element.key.as_deref() == Some("research-answer-scroll"))
            .unwrap();
        assert!(
            scroll.rect[3] <= RESEARCH_ANSWER_MAX_HEIGHT + 1.0,
            "{corner:?}: answer viewport {:?}",
            scroll.rect
        );
        assert!(
            card[3] <= RESEARCH_CARD_MAX_HEIGHT + 1.0,
            "{corner:?}: card {card:?}"
        );
        assert!(
            card[0] >= -0.5
                && card[1] >= -0.5
                && card[0] + card[2] <= size.0 + 0.5
                && card[1] + card[3] <= size.1 + 0.5,
            "{corner:?}: card {card:?} outside {size:?}"
        );
    }
}

#[test]
fn failure_cards_fit_and_keep_close_as_the_only_action_in_every_language() {
    let _lab = LabGuard::enable();
    let size = research_size();
    for language in LANGUAGES {
        let _english = English;
        crate::desktop::i18n::apply(Some(language));
        let (mut rt, _, _) = runtime(live_recording(), false, true, size);
        for failure in FAILURES {
            rt.update(move |capsule, _| {
                capsule.research.set_card(Some(Card {
                    save: crate::meeting::research::SaveState::Ready,
                    question: Some("Why is it down?".into()),
                    status: CardStatus::Failed(failure),
                }));
            });
            frame_n(&mut rt, 4);
            let expected = super::card::failure_copy(failure);
            let elements = rt.elements();
            let card = card_rect(&rt);
            assert!(
                card[3] <= RESEARCH_CARD_MAX_HEIGHT + 1.0,
                "{language} {failure:?}: card {card:?}"
            );
            let error = elements
                .iter()
                .find(|element| element.key.as_deref() == Some("research-error"))
                .unwrap();
            assert_eq!(
                error.text.as_deref(),
                Some(expected.as_str()),
                "{language} {failure:?}"
            );
            assert!(
                error.rect[0] >= card[0] + CARD_PAD - 0.5
                    && error.rect[0] + error.rect[2] <= card[0] + card[2] - CARD_PAD + 0.5
                    && error.rect[1] + error.rect[3] <= card[1] + card[3] - CARD_PAD + 0.5,
                "{language} {failure:?}: error {:?} outside card {card:?}",
                error.rect
            );
            let buttons: Vec<&str> = elements
                .iter()
                .filter(|element| {
                    element.role == "button"
                        && element.rect[0] >= card[0] - 0.5
                        && element.rect[1] >= card[1] - 0.5
                        && element.rect[0] + element.rect[2] <= card[0] + card[2] + 0.5
                        && element.rect[1] + element.rect[3] <= card[1] + card[3] + 0.5
                })
                .filter_map(|element| element.key.as_deref())
                .collect();
            assert_eq!(
                buttons,
                vec!["research-close", "research-copy", "research-save"],
                "{language} {failure:?}: Close and disabled Copy and Save are the actions"
            );
            let copy = elements
                .iter()
                .find(|element| element.key.as_deref() == Some("research-copy"))
                .unwrap();
            assert!(copy.disabled, "{language} {failure:?}");
            let save = elements
                .iter()
                .find(|element| element.key.as_deref() == Some("research-save"))
                .unwrap();
            assert!(save.disabled, "{language} {failure:?}");
        }
    }
}

#[test]
fn card_only_window_size_precedes_the_windows_recording_fit() {
    let _lab = LabGuard::enable();
    let (mut rt_state, _, _) = runtime(live_recording(), false, true, research_only_window_size());
    rt_state.update(|capsule, _| {
        capsule.card_only = true;
    });
    #[cfg(target_os = "windows")]
    rt_state.update(|capsule, _| {
        let mut fit = super::super::panel::WindowFit::default();
        assert_eq!(fit.next((400.0, 500.0), true), Some((400.0, 500.0)));
        capsule.recording_window = fit;
    });
    assert_eq!(rt_state.state.window_size(), research_only_window_size());
}

#[test]
fn every_window_state_reserves_room_for_a_long_research_card() {
    let _lab = LabGuard::enable();
    let max = super::super::metrics::MAX_WINDOW_HEIGHT;
    let min_stack = RESEARCH_CARD_MAX_HEIGHT + 64.0;
    for (name, size) in [
        ("call ended", call_ended_window_size()),
        (
            "automatic start",
            super::super::metrics::auto_started_window_size(),
        ),
        ("reminder", super::super::metrics::reminder_window_size()),
    ] {
        assert!(
            size.1 >= min_stack - 0.5,
            "{name} window {size:?} clips the card stack"
        );
        assert!(
            size.1 <= max,
            "{name} window {size:?} exceeds MAX_WINDOW_HEIGHT"
        );
        assert!(
            size.0 >= 260.0,
            "{name} window {size:?} narrower than the card"
        );
    }
    let card_only = super::super::metrics::research_only_window_size();
    assert_eq!(card_only, (260.0, RESEARCH_CARD_MAX_HEIGHT + 8.0));
    let labs = WindowLabs {
        radar: false,
        research: true,
    };
    for (name, base) in [
        ("resting pill", (158.0, 44.0)),
        ("open pill", (260.0, 184.0)),
        ("open pill with notices", (260.0, 250.0)),
    ] {
        let fit = labs.fit_cards(base);
        assert!(
            fit.1 >= base.1 + RESEARCH_WINDOW_EXTRA - 0.5,
            "{name} {fit:?} lost its research room"
        );
        assert!(fit.1 <= max, "{name} {fit:?} exceeds MAX_WINDOW_HEIGHT");
    }
    assert_eq!(labs.fit_cards((158.0, 44.0)).0, 260.0);
    let inherited = labs.fit_inherited((420.0, 500.0));
    assert_eq!(inherited, (420.0, max));
}

#[test]
fn every_lab_window_fits_a_768_point_work_area_in_every_corner() {
    let _lab = LabGuard::enable();
    let switches = recording_switches::room(true, true, true);
    let labs = WindowLabs {
        radar: true,
        research: true,
    };
    let size = recording_switches::fixed_window_with(switches, labs);
    assert!(
        size.1 + WINDOW_MARGIN + MENU_BAR <= 768.0,
        "top corner {size:?}"
    );
    assert!(
        size.1 + WINDOW_MARGIN + super::super::metrics::DOCK <= 768.0,
        "bottom corner {size:?}"
    );
    assert!(
        labs.fit_cards((260.0, 500.0)).1 + WINDOW_MARGIN + MENU_BAR <= 768.0,
        "Windows/drawn content stays inside the same work area"
    );
    assert!(
        labs.fit_inherited((420.0, 500.0)).1 + WINDOW_MARGIN + MENU_BAR <= 768.0,
        "inherited offer stays inside the same work area"
    );
    let answer = "Line: the answer keeps scrolling inside the card.\n".repeat(30);
    for corner in [
        MeetingIndicatorCorner::TopLeft,
        MeetingIndicatorCorner::TopRight,
        MeetingIndicatorCorner::BottomLeft,
        MeetingIndicatorCorner::BottomRight,
    ] {
        let (mut rt, _, _) = runtime(live_recording(), false, true, size);
        rt.update(|capsule, _| {
            capsule.corner = corner;
            capsule.research.set_card(Some(Card {
                save: crate::meeting::research::SaveState::Ready,
                question: Some("What is the full plan?".into()),
                status: CardStatus::Complete {
                    answer: answer.clone(),
                    sources: Vec::new(),
                    model: None,
                },
            }));
        });
        frame_n(&mut rt, 120);
        let card = card_rect(&rt);
        assert!(
            card[0] >= -0.5
                && card[1] >= -0.5
                && card[0] + card[2] <= size.0 + 0.5
                && card[1] + card[3] <= size.1 + 0.5,
            "{corner:?}: card {card:?} outside {size:?}"
        );
        assert!(
            card[3] <= RESEARCH_CARD_MAX_HEIGHT + 1.0,
            "{corner:?}: card {card:?}"
        );
    }
}
