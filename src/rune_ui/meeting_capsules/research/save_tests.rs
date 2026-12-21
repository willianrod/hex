use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use rune::Runtime;

use super::super::Capsule;
use super::super::metrics::{CARD_PAD, RESEARCH_CARD_MAX_HEIGHT};
use super::super::tests::runtime;
use super::card::{save_failure_copy, save_label};
use super::test_support::{English, LANGUAGES, frame_n, live_recording, research_size, tap};
use crate::meeting::research::{
    Card, CardStatus, Controller, LabGuard, ResearchSource, SaveError, SaveState, SavedResearch,
    Saver, opencode::OpenCodeAgent,
};

fn element(rt: &Runtime<Capsule>, key: &str) -> rune::ElementInfo {
    rt.elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some(key))
        .unwrap_or_else(|| panic!("missing {key}"))
}

fn completed(save: SaveState) -> Card {
    Card {
        question: Some("What did we decide?".into()),
        status: CardStatus::Complete {
            answer: "We chose the annual plan.".into(),
            model: None,
            sources: vec![ResearchSource {
                service: "Confluence".into(),
                title: "Launch plan".into(),
                link: Some("https://example.com/launch".into()),
            }],
        },
        save,
    }
}

fn working() -> Card {
    Card {
        question: Some("What did we decide?".into()),
        status: CardStatus::Working {
            progress: Default::default(),
            answer: String::new(),
        },
        save: SaveState::Ready,
    }
}

fn wait_for_save(rt: &mut Runtime<Capsule>, state: SaveState) -> Card {
    let deadline = Instant::now() + Duration::from_secs(2);
    loop {
        if let Some(card) = rt.state.research.card()
            && card.save == state
        {
            rt.update(|capsule, tx| capsule.stir(tx));
            frame_n(rt, 4);
            return card;
        }
        assert!(
            Instant::now() < deadline,
            "save never reached {state:?}; current {:?}",
            rt.state.research.card()
        );
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn controller_for(rt: &Runtime<Capsule>, card: Card, saver: Saver) -> Controller {
    let callback_state = rt.state.research.clone();
    let controller = Controller::with_saver(
        Arc::new(OpenCodeAgent::new()),
        Arc::new(move |update| {
            callback_state.apply(&update);
        }),
        saver,
    );
    controller.seed_card("research-meeting", card);
    controller
}

#[test]
fn save_waits_for_completion_and_disabled_states_are_localized() {
    let _lab = LabGuard::enable();
    let (mut rt, _, _) = runtime(live_recording(), false, true, research_size());
    rt.update(|capsule, _| {
        capsule.research.set_meeting_id(Some("research-meeting"));
        capsule.research.set_card(Some(working()));
    });
    frame_n(&mut rt, 6);
    let save = element(&rt, "research-save");
    assert_eq!(save.role, "button");
    assert_eq!(save.accessible_name.as_deref(), Some("Save"));
    assert!(save.disabled, "Save is disabled until the answer completes");
    tap(&mut rt, "research-save");
    assert!(
        rt.state
            .research
            .card()
            .is_some_and(|card| card.save == SaveState::Ready),
        "tapping a disabled Save does nothing"
    );

    rt.update(|capsule, _| capsule.research.set_card(Some(completed(SaveState::Ready))));
    frame_n(&mut rt, 6);
    assert!(!element(&rt, "research-save").disabled);

    rt.update(|capsule, _| {
        capsule
            .research
            .set_card(Some(completed(SaveState::Saving)))
    });
    frame_n(&mut rt, 4);
    let saving = element(&rt, "research-save");
    assert!(saving.disabled);
    assert_eq!(saving.accessible_name.as_deref(), Some("Saving…"));

    rt.update(|capsule, _| capsule.research.set_card(Some(completed(SaveState::Saved))));
    frame_n(&mut rt, 4);
    let saved = element(&rt, "research-save");
    assert_eq!(
        saved.role, "status",
        "Saved is a confirmation, not a button"
    );
    assert_eq!(saved.accessible_name.as_deref(), Some("Saved"));
    assert!(!saved.disabled);

    rt.update(|capsule, _| capsule.research.set_meeting_id(None));
    frame_n(&mut rt, 4);
    assert!(
        element(&rt, "research-save").disabled,
        "Save is disabled without a meeting id"
    );
}

#[test]
fn save_action_persists_the_card_flips_to_saved_and_keeps_copy_working() {
    let _lab = LabGuard::enable();
    let calls = Arc::new(Mutex::new(Vec::<(String, SavedResearch)>::new()));
    let recorded = Arc::clone(&calls);
    let saver: Saver = Arc::new(move |meeting_id, entry| {
        recorded
            .lock()
            .unwrap()
            .push((meeting_id.to_owned(), entry));
        Ok(())
    });
    let (mut rt, _, _) = runtime(live_recording(), false, true, research_size());
    let card = completed(SaveState::Ready);
    let controller = controller_for(&rt, card.clone(), saver);
    let generation = controller.generation();
    rt.update(move |capsule, _| {
        capsule
            .research
            .install(controller.clone(), "research-meeting", generation);
        capsule.research.set_card(Some(card.clone()));
    });
    frame_n(&mut rt, 8);
    let save = element(&rt, "research-save");
    assert!(!save.disabled);
    assert_eq!(save.accessible_name.as_deref(), Some("Save"));

    tap(&mut rt, "research-save");
    let saved = wait_for_save(&mut rt, SaveState::Saved);
    assert!(saved.is_complete());
    assert_eq!(
        element(&rt, "research-save").accessible_name.as_deref(),
        Some("Saved")
    );
    assert_eq!(element(&rt, "research-save").role, "status");
    assert!(!element(&rt, "research-save").disabled);
    assert_eq!(
        element(&rt, "research-answer").text.as_deref(),
        Some("We chose the annual plan."),
        "the card stays readable after saving"
    );
    let recorded = calls.lock().unwrap().clone();
    assert_eq!(recorded.len(), 1);
    assert_eq!(recorded[0].0, "research-meeting");
    assert_eq!(
        recorded[0].1.question.as_deref(),
        Some("What did we decide?")
    );
    assert_eq!(recorded[0].1.answer, "We chose the annual plan.");
    assert_eq!(recorded[0].1.sources.len(), 1);
    assert_eq!(recorded[0].1.session_id, "ses_research_test");
    assert_eq!(recorded[0].1.model, None);
    assert!(recorded[0].1.created_at_ms > 0);

    tap(&mut rt, "research-copy");
    let payload = rt.copy_request.take().expect("Copy still works");
    assert_eq!(
        &*payload,
        "Question: What did we decide?\n\nWe chose the annual plan.\n\n\
         Sources:\n- Confluence: Launch plan — https://example.com/launch"
    );
}

#[test]
fn failed_save_shows_a_clear_error_stays_unsaved_and_retries() {
    let _lab = LabGuard::enable();
    let attempts = Arc::new(Mutex::new(0usize));
    let saver_attempts = Arc::clone(&attempts);
    let saver: Saver = Arc::new(move |_, _| {
        let mut attempts = saver_attempts.lock().unwrap();
        *attempts += 1;
        if *attempts == 1 {
            Err(SaveError::Failed)
        } else {
            Ok(())
        }
    });
    let (mut rt, _, _) = runtime(live_recording(), false, true, research_size());
    let card = completed(SaveState::Ready);
    let controller = controller_for(&rt, card.clone(), saver);
    let generation = controller.generation();
    rt.update(move |capsule, _| {
        capsule
            .research
            .install(controller.clone(), "research-meeting", generation);
        capsule.research.set_card(Some(card.clone()));
    });
    frame_n(&mut rt, 8);

    tap(&mut rt, "research-save");
    let failed = wait_for_save(&mut rt, SaveState::Failed);
    assert!(failed.can_save());
    assert_eq!(
        element(&rt, "research-save").accessible_name.as_deref(),
        Some("Try again")
    );
    assert!(!element(&rt, "research-save").disabled);
    let error = element(&rt, "research-save-error");
    assert_eq!(error.role, "status");
    assert_eq!(
        error.accessible_name.as_deref(),
        Some(save_failure_copy().as_str())
    );
    assert_eq!(
        element(&rt, "research-save-error-text").text.as_deref(),
        Some(save_failure_copy().as_str())
    );
    assert_eq!(
        element(&rt, "research-answer").text.as_deref(),
        Some("We chose the annual plan."),
        "the answer stays readable after a failed save"
    );
    let card_rect = element(&rt, "research-card").rect;
    assert!(card_rect[3] <= RESEARCH_CARD_MAX_HEIGHT + 1.0);
    assert_eq!(*attempts.lock().unwrap(), 1);

    tap(&mut rt, "research-save");
    wait_for_save(&mut rt, SaveState::Saved);
    assert_eq!(
        element(&rt, "research-save").accessible_name.as_deref(),
        Some("Saved")
    );
    assert!(rt.find("research-save-error").is_none());
    assert_eq!(*attempts.lock().unwrap(), 2);
}

#[test]
fn a_save_worker_spawn_failure_shows_a_retryable_error_and_retries() {
    let _lab = LabGuard::enable();
    let calls = Arc::new(Mutex::new(0usize));
    let saver_calls = Arc::clone(&calls);
    let saver: Saver = Arc::new(move |_, _| {
        *saver_calls.lock().unwrap() += 1;
        Ok(())
    });
    let (mut rt, _, _) = runtime(live_recording(), false, true, research_size());
    let card = completed(SaveState::Ready);
    let controller = controller_for(&rt, card.clone(), saver);
    let generation = controller.generation();
    rt.update(move |capsule, _| {
        capsule
            .research
            .install(controller.clone(), "research-meeting", generation);
        capsule.research.set_card(Some(card.clone()));
    });
    frame_n(&mut rt, 8);
    rt.update(|capsule, tx| {
        // Any failure from the spawn call itself must flip the card to Failed.
        let installed = capsule.research.savable_controller().unwrap();
        capsule.spawn_research_save(installed, tx, |_| {
            Err(std::io::Error::other("cannot spawn"))
        });
    });
    let failed = wait_for_save(&mut rt, SaveState::Failed);
    assert!(failed.can_save());
    assert_eq!(
        element(&rt, "research-save").accessible_name.as_deref(),
        Some("Try again")
    );
    assert!(!element(&rt, "research-save").disabled);
    let error = element(&rt, "research-save-error");
    assert_eq!(error.role, "status");
    assert_eq!(
        error.accessible_name.as_deref(),
        Some(save_failure_copy().as_str())
    );
    assert_eq!(
        element(&rt, "research-save-error-text").text.as_deref(),
        Some(save_failure_copy().as_str())
    );
    assert_eq!(
        *calls.lock().unwrap(),
        0,
        "no saver runs when the worker never starts"
    );

    tap(&mut rt, "research-save");
    wait_for_save(&mut rt, SaveState::Saved);
    assert_eq!(*calls.lock().unwrap(), 1, "retrying Save succeeds");
}

#[test]
fn unsaved_cards_close_stop_and_lab_off_without_calling_the_saver() {
    let _lab = LabGuard::enable();
    let calls = Arc::new(Mutex::new(0usize));
    let saver_calls = Arc::clone(&calls);
    let saver: Saver = Arc::new(move |_, _| {
        *saver_calls.lock().unwrap() += 1;
        Ok(())
    });
    let (mut rt, _, _) = runtime(live_recording(), false, true, research_size());
    let card = completed(SaveState::Ready);
    let controller = controller_for(&rt, card.clone(), saver.clone());
    let generation = controller.generation();
    rt.update(move |capsule, _| {
        capsule
            .research
            .install(controller.clone(), "research-meeting", generation);
        capsule.research.set_card(Some(card.clone()));
    });
    frame_n(&mut rt, 6);
    tap(&mut rt, "research-close");
    assert!(rt.state.research.card().is_none());
    assert_eq!(
        *calls.lock().unwrap(),
        0,
        "closed research is never written"
    );

    let card = completed(SaveState::Ready);
    let controller = controller_for(&rt, card.clone(), saver);
    let generation = controller.generation();
    rt.update(move |capsule, tx| {
        capsule
            .research
            .install(controller.clone(), "research-meeting", generation);
        capsule.research.set_card(Some(card.clone()));
        capsule.mark_stopping();
        capsule.stir(tx);
    });
    frame_n(&mut rt, 4);
    assert!(rt.state.research.card().is_none());
    assert_eq!(
        *calls.lock().unwrap(),
        0,
        "stopped research is never written"
    );

    let card = completed(SaveState::Ready);
    let controller = controller_for(&rt, card.clone(), saver_for_nothing());
    let generation = controller.generation();
    rt.update(move |capsule, _| {
        capsule
            .research
            .install(controller.clone(), "research-meeting", generation);
        capsule.research.set_card(Some(card.clone()));
    });
    drop(_lab);
    rt.update(|capsule, tx| capsule.save_research(tx));
    assert_eq!(
        *calls.lock().unwrap(),
        0,
        "no save runs while the lab is off"
    );
}

fn saver_for_nothing() -> Saver {
    Arc::new(|_, _| Ok(()))
}

#[test]
fn save_failure_is_visible_outside_a_scrolled_long_answer() {
    let _lab = LabGuard::enable();
    let answer = (0..30)
        .map(|index| format!("Line {index}: the answer keeps coming with details."))
        .collect::<Vec<_>>()
        .join("\n");
    let (mut rt, _, _) = runtime(live_recording(), false, true, research_size());
    let answer_for_card = answer.clone();
    rt.update(move |capsule, _| {
        capsule.research.set_meeting_id(Some("research-meeting"));
        capsule.research.set_card(Some(Card {
            save: SaveState::Ready,
            question: Some("What is the full plan?".into()),
            status: CardStatus::Complete {
                answer: answer_for_card.clone(),
                model: None,
                sources: vec![ResearchSource {
                    service: "Confluence".into(),
                    title: "Launch plan".into(),
                    link: Some("https://example.com/launch".into()),
                }],
            },
        }));
    });
    frame_n(&mut rt, 60);
    let scroll = element(&rt, "research-answer-scroll").rect;
    let (x, y) = (scroll[0] + scroll[2] / 2.0, scroll[1] + scroll[3] / 2.0);
    rt.pointer_move(x, y);
    rt.frame(1.0 / 60.0);
    // Move the answer away from the top, then fail the save.
    rt.wheel(x, y, -120.0);
    for _ in 0..30 {
        rt.frame(1.0 / 60.0);
    }
    assert_eq!(
        rt.scroll_pinned("research-answer-scroll"),
        Some(false),
        "a completed answer is hand-scrolled"
    );
    let answer_for_card = answer.clone();
    rt.update(move |capsule, _| {
        capsule.research.set_card(Some(Card {
            save: SaveState::Failed,
            question: Some("What is the full plan?".into()),
            status: CardStatus::Complete {
                answer: answer_for_card.clone(),
                model: None,
                sources: vec![ResearchSource {
                    service: "Confluence".into(),
                    title: "Launch plan".into(),
                    link: Some("https://example.com/launch".into()),
                }],
            },
        }));
    });
    frame_n(&mut rt, 20);
    let card = element(&rt, "research-card").rect;
    let error = element(&rt, "research-save-error");
    assert_eq!(error.role, "status");
    assert_eq!(
        error.accessible_name.as_deref(),
        Some(save_failure_copy().as_str())
    );
    assert!(
        !error.path.contains("research-answer-scroll") && error.path.contains("research-card"),
        "save failure sits outside the scroll body: {}",
        error.path
    );
    assert!(
        error.rect[0] >= card[0] + CARD_PAD - 0.5
            && error.rect[0] + error.rect[2] <= card[0] + card[2] - CARD_PAD + 0.5
            && error.rect[1] >= card[1] + CARD_PAD - 0.5
            && error.rect[1] + error.rect[3] <= card[1] + card[3] - CARD_PAD + 0.5,
        "save failure inside the card: {:?} in {card:?}",
        error.rect
    );
    assert!(
        error.rect[3] > 0.0 && error.opacity > 0.9,
        "save failure is always visible: {:?}",
        error.rect
    );
    assert!(
        card[3] <= RESEARCH_CARD_MAX_HEIGHT + 1.0,
        "long answer with a save failure stays within the card bound: {card:?}"
    );
}

#[test]
fn save_labels_and_failure_copy_render_in_every_language_and_every_corner() {
    crate::desktop::i18n::apply(Some("en"));
    let english_error = save_failure_copy();
    assert_eq!(
        english_error,
        "Couldn't save the research to this meeting. Try again."
    );
    let english_save = save_label(SaveState::Ready);
    let english_saved = save_label(SaveState::Saved);
    let english_saving = save_label(SaveState::Saving);
    let english_retry = save_label(SaveState::Failed);
    assert_eq!(english_retry, "Try again");
    let size = research_size();
    let _lab = LabGuard::enable();
    for language in LANGUAGES {
        let _english = English;
        crate::desktop::i18n::apply(Some(language));
        let error = save_failure_copy();
        assert!(!error.is_empty(), "{language}");
        if language != "en" {
            assert_ne!(error, english_error, "{language} fell back to English");
            assert_ne!(
                save_label(SaveState::Ready),
                english_save,
                "{language} Save"
            );
            assert_ne!(
                save_label(SaveState::Saved),
                english_saved,
                "{language} Saved"
            );
            assert_ne!(
                save_label(SaveState::Saving),
                english_saving,
                "{language} Saving"
            );
            assert_ne!(
                save_label(SaveState::Failed),
                english_retry,
                "{language} Retry"
            );
        }
        for corner in [
            crate::app_settings::MeetingIndicatorCorner::TopLeft,
            crate::app_settings::MeetingIndicatorCorner::TopRight,
            crate::app_settings::MeetingIndicatorCorner::BottomLeft,
            crate::app_settings::MeetingIndicatorCorner::BottomRight,
        ] {
            let (mut rt, _, _) = runtime(live_recording(), false, true, size);
            rt.update(move |capsule, _| {
                capsule.corner = corner;
                capsule.research.set_meeting_id(Some("research-meeting"));
                capsule
                    .research
                    .set_card(Some(completed(SaveState::Failed)));
            });
            frame_n(&mut rt, 8);
            let card = element(&rt, "research-card").rect;
            assert!(
                card[0] >= -0.5
                    && card[1] >= -0.5
                    && card[0] + card[2] <= size.0 + 0.5
                    && card[1] + card[3] <= size.1 + 0.5,
                "{language} {corner:?}: card {card:?} outside {size:?}"
            );
            assert!(
                card[3] <= RESEARCH_CARD_MAX_HEIGHT + 1.0,
                "{language} {corner:?}: card {card:?}"
            );
            let error_el = element(&rt, "research-save-error");
            assert_eq!(
                error_el.accessible_name.as_deref(),
                Some(error.as_str()),
                "{language} {corner:?}"
            );
            let inner_right = card[0] + card[2] - CARD_PAD + 0.5;
            for key in ["research-save", "research-copy", "research-close"] {
                let button = element(&rt, key);
                assert!(
                    button.rect[0] >= card[0] + CARD_PAD - 0.5
                        && button.rect[0] + button.rect[2] <= inner_right,
                    "{language} {corner:?}: {key} {:?} outside card {card:?}",
                    button.rect
                );
            }
            let save = element(&rt, "research-save");
            assert_eq!(
                save.accessible_name.as_deref(),
                Some(save_label(SaveState::Failed).as_str()),
                "{language} {corner:?}"
            );
            assert_eq!(
                save_label(SaveState::Failed),
                crate::desktop::i18n::tr("Try again")
            );
            assert!(!save.disabled);
        }
    }
}

#[test]
fn long_answers_with_save_states_fit_every_language() {
    let _lab = LabGuard::enable();
    let answer = (0..30)
        .map(|index| format!("Line {index}: the answer keeps streaming with details."))
        .collect::<Vec<_>>()
        .join("\n");
    let size = research_size();
    for language in LANGUAGES {
        crate::desktop::i18n::apply(Some(language));
        for save in [SaveState::Ready, SaveState::Saved, SaveState::Failed] {
            let (mut rt, _, _) = runtime(live_recording(), false, true, size);
            let answer = answer.clone();
            rt.update(move |capsule, _| {
                capsule.corner = crate::app_settings::MeetingIndicatorCorner::BottomRight;
                capsule.research.set_meeting_id(Some("research-meeting"));
                capsule.research.set_card(Some(Card {
                    question: Some("What is the full plan?".into()),
                    status: CardStatus::Complete {
                        answer,
                        model: None,
                        sources: vec![ResearchSource {
                            service: "Confluence".into(),
                            title: "Launch plan".into(),
                            link: Some("https://example.com/launch".into()),
                        }],
                    },
                    save,
                }));
            });
            frame_n(&mut rt, 60);
            let card = element(&rt, "research-card").rect;
            assert!(
                card[3] <= RESEARCH_CARD_MAX_HEIGHT + 1.0,
                "{language} {save:?}: card {card:?} exceeds bound"
            );
            assert!(
                card[0] >= -0.5
                    && card[1] >= -0.5
                    && card[0] + card[2] <= size.0 + 0.5
                    && card[1] + card[3] <= size.1 + 0.5,
                "{language} {save:?}: card {card:?} outside {size:?}"
            );
        }
    }
    crate::desktop::i18n::apply(Some("en"));
}

#[test]
fn saving_keeps_focus_in_the_card_and_announces_saved() {
    let _lab = LabGuard::enable();
    let calls = Arc::new(Mutex::new(Vec::<(String, SavedResearch)>::new()));
    let recorded = Arc::clone(&calls);
    let saver: Saver = Arc::new(move |meeting_id, entry| {
        recorded
            .lock()
            .unwrap()
            .push((meeting_id.to_owned(), entry));
        Ok(())
    });
    let (mut rt, _, _) = runtime(live_recording(), false, true, research_size());
    let card = completed(SaveState::Ready);
    let controller = controller_for(&rt, card.clone(), saver);
    let generation = controller.generation();
    rt.update(move |capsule, _| {
        capsule
            .research
            .install(controller.clone(), "research-meeting", generation);
        capsule.research.set_card(Some(card.clone()));
    });
    frame_n(&mut rt, 8);
    rt.update(|_, tx| tx.focus("research-save", true));
    frame_n(&mut rt, 2);
    assert_eq!(
        rt.elements()
            .into_iter()
            .find(|element| element.focused)
            .and_then(|element| element.key),
        Some("research-save".to_owned())
    );
    tap(&mut rt, "research-save");
    wait_for_save(&mut rt, SaveState::Saved);
    let focused = rt
        .elements()
        .into_iter()
        .find(|element| element.focused)
        .expect("focus stays inside the capsule when Save becomes Saved");
    assert!(
        focused.path.contains("research-card"),
        "focus stays in the research card: {focused:?}"
    );
    assert_eq!(
        focused.key.as_deref(),
        Some("research-copy"),
        "focus hands off to the next card action"
    );
    let saved = element(&rt, "research-save");
    assert_eq!(saved.role, "status");
    let tree = rt.accessibility_json();
    fn nodes(value: &serde_json::Value, out: &mut Vec<serde_json::Value>) {
        out.push(value.clone());
        for child in value["children"].as_array().into_iter().flatten() {
            nodes(child, out);
        }
    }
    let mut all = Vec::new();
    nodes(&tree, &mut all);
    let saved_node = all
        .iter()
        .find(|node| node["key"].as_str() == Some("research-save"))
        .expect("saved tag in the accessibility tree");
    assert!(
        saved_node["states"]
            .as_array()
            .is_some_and(|states| states.iter().any(|state| state == "live-polite")),
        "Saved is announced as a polite status: {saved_node:?}"
    );
}

#[test]
fn action_rows_fit_every_language_for_saving_copied_and_saved_copied() {
    let _lab = LabGuard::enable();
    let answer = (0..30)
        .map(|index| format!("Line {index}: the answer keeps streaming with details."))
        .collect::<Vec<_>>()
        .join("\n");
    let size = research_size();
    for language in LANGUAGES {
        let _english = English;
        crate::desktop::i18n::apply(Some(language));
        for (name, save, copied) in [
            ("saving", SaveState::Saving, false),
            ("copied", SaveState::Ready, true),
            ("saved-copied", SaveState::Saved, true),
        ] {
            let (mut rt, _, _) = runtime(live_recording(), false, true, size);
            let answer = answer.clone();
            rt.update(move |capsule, _| {
                capsule.corner = crate::app_settings::MeetingIndicatorCorner::BottomRight;
                capsule.research.set_meeting_id(Some("research-meeting"));
                capsule.research.set_card(Some(Card {
                    question: Some("What is the full plan?".into()),
                    status: CardStatus::Complete {
                        answer,
                        model: None,
                        sources: vec![ResearchSource {
                            service: "Confluence".into(),
                            title: "Launch plan".into(),
                            link: Some("https://example.com/launch".into()),
                        }],
                    },
                    save,
                }));
                if copied {
                    capsule.research.mark_copied();
                }
            });
            frame_n(&mut rt, 60);
            let card = element(&rt, "research-card").rect;
            assert!(
                card[3] <= RESEARCH_CARD_MAX_HEIGHT + 1.0,
                "{language} {name}: card {card:?} exceeds bound"
            );
            assert!(
                card[0] >= -0.5
                    && card[1] >= -0.5
                    && card[0] + card[2] <= size.0 + 0.5
                    && card[1] + card[3] <= size.1 + 0.5,
                "{language} {name}: card {card:?} outside {size:?}"
            );
            let inner_left = card[0] + CARD_PAD - 0.5;
            let inner_right = card[0] + card[2] - CARD_PAD + 0.5;
            let inner_top = card[1] + CARD_PAD - 0.5;
            let inner_bottom = card[1] + card[3] - CARD_PAD + 0.5;
            let mut keys = vec!["research-close", "research-copy", "research-save"];
            if copied {
                keys.push("research-copied");
            }
            for key in keys {
                let action = element(&rt, key);
                assert!(
                    action.rect[0] >= inner_left
                        && action.rect[0] + action.rect[2] <= inner_right
                        && action.rect[1] >= inner_top
                        && action.rect[1] + action.rect[3] <= inner_bottom,
                    "{language} {name}: {key} {:?} clipped or outside card inner {card:?}",
                    action.rect
                );
                assert!(
                    action.visible[2] >= action.rect[2] - 0.5
                        && action.visible[3] >= action.rect[3] - 0.5,
                    "{language} {name}: {key} is clipped: visible {:?} rect {:?}",
                    action.visible,
                    action.rect
                );
            }
            if copied {
                let hint = element(&rt, "research-copied");
                assert_eq!(hint.role, "status", "{language} {name}: Copied is a status");
                let actions = element(&rt, "research-actions").rect;
                assert!(
                    hint.rect[1] + hint.rect[3] <= actions[1] + 0.5,
                    "{language} {name}: Copied hint {:?} overlaps actions {actions:?}",
                    hint.rect
                );
            }
            if save == SaveState::Saving {
                assert!(element(&rt, "research-save").disabled);
                assert_eq!(
                    element(&rt, "research-save").accessible_name.as_deref(),
                    Some(crate::desktop::i18n::tr("Saving…"))
                );
            }
            if save == SaveState::Saved {
                assert_eq!(element(&rt, "research-save").role, "status");
                assert_eq!(
                    element(&rt, "research-save").accessible_name.as_deref(),
                    Some(crate::desktop::i18n::tr("Saved"))
                );
            }
        }
    }
    crate::desktop::i18n::apply(Some("en"));
}
