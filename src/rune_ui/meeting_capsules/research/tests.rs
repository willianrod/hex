use std::sync::Arc;
use std::time::{Duration, Instant};

use rune::Runtime;

use super::super::metrics::{
    RESEARCH_ANSWER_MAX_HEIGHT, RESEARCH_CARD_MAX_HEIGHT, RESEARCH_WINDOW_EXTRA, WindowLabs,
    call_ended_window_size,
};
use super::super::recording_switches;
use super::super::tests::runtime;
use super::super::{Capsule, Kind, Recording, State};
use crate::app_settings::MeetingIndicatorCorner;
use crate::meeting::research::{Card, CardStatus, CardUpdate, Failure, LabGuard};

fn live_recording() -> Kind {
    Kind::Recording(Recording {
        id: "research-meeting".into(),
        title: "Design sync".into(),
        started: Instant::now() - Duration::from_secs(30),
        automatic: false,
        warning: None,
    })
}

fn window_size(research: bool) -> (f32, f32) {
    recording_switches::fixed_window_with(
        0.0,
        WindowLabs {
            radar: false,
            research,
        },
    )
}

fn research_size() -> (f32, f32) {
    window_size(true)
}

fn base_size() -> (f32, f32) {
    window_size(false)
}

fn frame_n(rt: &mut Runtime<Capsule>, frames: usize) {
    for _ in 0..frames {
        rt.frame(1.0 / 60.0);
    }
    rt.settle_all();
    rt.frame(0.0);
}

fn card_rect(rt: &Runtime<Capsule>) -> [f32; 4] {
    rt.elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some("research-card"))
        .map(|element| element.rect)
        .expect("research card drawn")
}

fn tap(rt: &mut Runtime<Capsule>, key: &str) {
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("missing {key}"));
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    frame_n(rt, 2);
}

#[test]
fn a_research_card_shows_question_working_state_and_named_close_control() {
    let _lab = LabGuard::enable();
    let (mut rt, _, _) = runtime(live_recording(), false, true, research_size());
    rt.update(|capsule, _| {
        capsule.research.set_card(Some(Card {
            question: Some("What did we decide about pricing?".into()),
            status: CardStatus::Working,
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
    let body = elements
        .iter()
        .find(|element| element.key.as_deref() == Some("research-body"))
        .unwrap();
    assert_eq!(body.role, "status");
    assert!(
        body.accessible_name.as_deref()
            == Some("What did we decide about pricing? Checking the meeting and workspace…"),
        "{:?}",
        body.accessible_name
    );
    let close = elements
        .iter()
        .find(|element| element.key.as_deref() == Some("research-close"))
        .unwrap();
    assert_eq!(close.role, "button");
    assert_eq!(close.accessible_name.as_deref(), Some("Close"));
    assert!(close.focusable);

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
                question: Some("What is the full plan?".into()),
                status: CardStatus::Complete {
                    answer: answer.clone(),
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
    assert_eq!(error.text.as_deref(), Some("OpenCode isn't running"));

    // The same card state draws nothing while the lab gate is off.
    drop(_lab);
    let (mut rt_off, _, _) = runtime(live_recording(), false, true, research_size());
    rt_off.update(|capsule, _| {
        capsule.research.set_card(Some(Card {
            question: Some("Should stay hidden".into()),
            status: CardStatus::Working,
        }));
    });
    frame_n(&mut rt_off, 8);
    assert!(rt_off.find("research-card").is_none());
}

#[test]
fn card_header_falls_back_to_researching_only_while_working() {
    let _lab = LabGuard::enable();
    let size = research_size();
    let (mut rt, _, _) = runtime(live_recording(), false, true, size);
    let header = |rt: &Runtime<Capsule>| {
        rt.elements()
            .into_iter()
            .find(|element| element.key.as_deref() == Some("research-question"))
            .and_then(|element| element.text)
    };
    rt.update(|capsule, _| {
        capsule.research.set_card(Some(Card {
            question: None,
            status: CardStatus::Working,
        }));
    });
    frame_n(&mut rt, 8);
    assert_eq!(header(&rt).as_deref(), Some("Researching…"));

    rt.update(|capsule, _| {
        capsule.research.set_card(Some(Card {
            question: None,
            status: CardStatus::Complete {
                answer: "The answer.".into(),
            },
        }));
    });
    frame_n(&mut rt, 4);
    assert_eq!(header(&rt).as_deref(), Some("Research"));

    rt.update(|capsule, _| {
        capsule.research.set_card(Some(Card {
            question: None,
            status: CardStatus::Failed(Failure::NotRunning),
        }));
    });
    frame_n(&mut rt, 4);
    assert_eq!(header(&rt).as_deref(), Some("Research"));

    rt.update(|capsule, _| {
        capsule.research.set_card(Some(Card {
            question: Some("What is the plan?".into()),
            status: CardStatus::Complete {
                answer: "The answer.".into(),
            },
        }));
    });
    frame_n(&mut rt, 4);
    assert_eq!(header(&rt).as_deref(), Some("What is the plan?"));
}

fn test_controller() -> crate::meeting::research::Controller {
    crate::meeting::research::Controller::new(
        Arc::new(crate::meeting::research::opencode::OpenCodeAgent::new()),
        Arc::new(|_| {}),
    )
}

#[test]
fn old_card_callbacks_are_ignored_after_stopping_or_leaving_recording() {
    let _lab = LabGuard::enable();
    let size = research_size();
    let (mut rt, _, _) = runtime(live_recording(), false, true, size);
    let controller = test_controller();
    let generation = controller.generation();
    rt.update(move |capsule, _| {
        capsule
            .research
            .install(controller.clone(), "research-meeting", generation);
        capsule.research.set_card(Some(Card {
            question: Some("Old".into()),
            status: CardStatus::Working,
        }));
    });
    frame_n(&mut rt, 2);
    assert!(rt.find("research-card").is_some());
    rt.update(move |capsule, tx| {
        assert!(capsule.apply_research_card(&CardUpdate {
            generation: generation + 1,
            card: Some(Card {
                question: Some("Live".into()),
                status: CardStatus::Working,
            }),
        }));
        capsule.mark_stopping();
        assert!(
            capsule.research.card().is_none(),
            "stopping clears immediately"
        );
        assert!(!capsule.apply_research_card(&CardUpdate {
            generation: generation + 2,
            card: Some(Card {
                question: Some("Late".into()),
                status: CardStatus::Complete {
                    answer: "Stale answer".into(),
                },
            }),
        }));
        assert!(capsule.research.card().is_none());
        capsule.capture_stopped();
        assert!(!capsule.apply_research_card(&CardUpdate {
            generation: generation + 3,
            card: Some(Card {
                question: Some("Later".into()),
                status: CardStatus::Working,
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
    rt.update(move |capsule, tx| {
        capsule
            .research
            .install(controller.clone(), "research-meeting", generation);
        assert!(capsule.apply_research_card(&CardUpdate {
            generation,
            card: Some(Card {
                question: Some("Still recording?".into()),
                status: CardStatus::Working,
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
            generation: generation + 1,
            card: Some(Card {
                question: Some("Still recording?".into()),
                status: CardStatus::Complete {
                    answer: "Yes, still here.".into(),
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
    rt.update(move |capsule, _| {
        capsule
            .research
            .install(controller.clone(), "research-meeting", generation);
        capsule.research.set_card(Some(Card {
            question: Some("Old".into()),
            status: CardStatus::Working,
        }));
    });

    // Close invalidates a completion that was already on its way.
    rt.update(|capsule, tx| capsule.dismiss_research(tx));
    assert!(rt.state.research.card().is_none());
    let closed_generation = rt.state.research.generation();
    assert!(closed_generation > generation);
    rt.update(move |capsule, _| {
        assert!(!capsule.apply_research_card(&CardUpdate {
            generation,
            card: Some(Card {
                question: Some("Old".into()),
                status: CardStatus::Complete {
                    answer: "Too late".into(),
                },
            }),
        }));
        assert!(capsule.research.card().is_none());
    });

    // A new trigger's Working card is not overwritten by an older completion.
    rt.update(move |capsule, _| {
        let new_generation = closed_generation + 2;
        assert!(capsule.apply_research_card(&CardUpdate {
            generation: new_generation,
            card: Some(Card {
                question: Some("New".into()),
                status: CardStatus::Working,
            }),
        }));
        assert!(!capsule.apply_research_card(&CardUpdate {
            generation: closed_generation + 1,
            card: Some(Card {
                question: Some("Old".into()),
                status: CardStatus::Complete {
                    answer: "Stale".into(),
                },
            }),
        }));
        let card = capsule.research.card().unwrap();
        let card = &card;
        assert_eq!(card.question.as_deref(), Some("New"));
        assert!(matches!(card.status, CardStatus::Working));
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
            question: Some("Close me?".into()),
            status: CardStatus::Working,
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
fn capsule_keys_follow_the_research_lab_and_escape_is_inert_while_off() {
    let size = research_size();
    let (mut rt, _, _) = runtime(live_recording(), false, true, size);
    rt.on_key = Some(super::overlay_key);
    rt.update(|capsule, _| {
        capsule.research.set_card(Some(Card {
            question: Some("Stay open?".into()),
            status: CardStatus::Working,
        }));
    });
    frame_n(&mut rt, 4);
    assert_eq!(super::capsule_key_policy(), rune::KeyPolicy::None);
    rt.key(rune::KeyEvent {
        key: rune::Key::Escape,
        mods: rune::Mods::default(),
    });
    frame_n(&mut rt, 2);
    assert!(
        rt.state.research.card().is_some(),
        "Escape is inert while the lab is off"
    );

    let _lab = LabGuard::enable();
    assert_eq!(
        super::capsule_key_policy(),
        rune::KeyPolicy::OnDemand,
        "only an enabled research lab asks the capsule for keys"
    );
    rt.key(rune::KeyEvent {
        key: rune::Key::Escape,
        mods: rune::Mods::default(),
    });
    frame_n(&mut rt, 2);
    assert!(rt.state.research.card().is_none());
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
            question: Some("Private?".into()),
            status: CardStatus::Working,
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
            question: Some("Temporary".into()),
            status: CardStatus::Working,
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
    rt.update(move |capsule, tx| {
        capsule
            .research
            .install(controller.clone(), "research-meeting", generation);
        assert!(capsule.apply_research_card(&CardUpdate {
            generation,
            card: Some(Card {
                question: Some("Still here?".into()),
                status: CardStatus::Working,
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
    rt.update(move |capsule, _| {
        capsule.resize = Some(Arc::new(move |size| sink.lock().unwrap().push(size)));
        capsule
            .research
            .install(controller.clone(), "research-meeting", generation);
    });
    let _lab = LabGuard::enable();
    rt.update(move |capsule, _| {
        assert!(capsule.apply_research_card(&CardUpdate {
            generation,
            card: Some(Card {
                question: Some("Mid-recording?".into()),
                status: CardStatus::Working,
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

#[test]
fn host_escape_closes_the_card_after_the_lab_is_enabled_following_launch() {
    let (mut rt, _, _) = runtime(live_recording(), false, true, research_size());
    rt.update(|capsule, _| {
        capsule.research.set_card(Some(Card {
            question: Some("Host escape?".into()),
            status: CardStatus::Working,
        }));
    });
    let _lab = LabGuard::enable();
    rt.update(|capsule, tx| assert!(capsule.escape_research(tx)));
    assert!(rt.state.research.card().is_none());
    assert!(matches!(rt.state.state, State::Recording { .. }));
}
