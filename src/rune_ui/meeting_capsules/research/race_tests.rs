//! Deterministic cross-recording races for the capsule's shared research
//! state: stale teardown and stale queued updates must not touch the next
//! recording's controller or card.

use super::super::tests::runtime;
use super::test_support::{frame_n, live_recording, research_size, test_controller, working};
use crate::meeting::research::{Card, CardStatus, CardUpdate, LabGuard};

#[test]
fn old_recording_teardown_does_not_clear_the_next_recordings_card() {
    let _lab = LabGuard::enable();
    let size = research_size();
    let (mut rt, _, _) = runtime(live_recording(), false, true, size);
    let old = test_controller();
    let new = test_controller();
    let old_owner = old.owner();
    let old_generation = old.generation();
    let new_owner = new.owner();
    let new_generation = new.generation();
    assert_eq!(
        old_generation, new_generation,
        "each recording's controller starts at generation zero"
    );
    assert_ne!(old_owner, new_owner);
    rt.update(move |capsule, _| {
        capsule
            .research
            .install(old.clone(), "old-recording", old_generation);
        capsule
            .research
            .install(new.clone(), "new-recording", new_generation);
        assert!(capsule.apply_research_card(&CardUpdate {
            owner: new_owner,
            generation: new_generation,
            card: Some(Card {
                save: crate::meeting::research::SaveState::Ready,
                question: Some("New recording question".into()),
                status: working(),
            }),
        }));
        // The old tick thread wakes after the next recording installed and
        // runs its teardown and halt; it must not clear the new state.
        assert!(!capsule.research.uninstall(old_owner));
        old.halt();
        assert!(capsule.research.has_controller());
        assert!(capsule.research.is_for("new-recording"));
        assert_eq!(
            capsule
                .research
                .card()
                .and_then(|card| card.question)
                .as_deref(),
            Some("New recording question")
        );
        assert!(capsule.apply_research_card(&CardUpdate {
            owner: new_owner,
            generation: new_generation + 1,
            card: Some(Card {
                save: crate::meeting::research::SaveState::Ready,
                question: Some("New recording question".into()),
                status: CardStatus::Complete {
                    answer: "Fresh answer.".into(),
                    sources: Vec::new(),
                    model: None,
                },
            }),
        }));
    });
    frame_n(&mut rt, 8);
    assert!(rt.find("research-card").is_some());
    let answer = rt
        .elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some("research-answer"))
        .and_then(|element| element.text);
    assert_eq!(answer.as_deref(), Some("Fresh answer."));
}

#[test]
fn late_queued_update_from_previous_controller_is_rejected_by_new_recording() {
    let _lab = LabGuard::enable();
    let size = research_size();
    let (mut rt, _, _) = runtime(live_recording(), false, true, size);
    let old = test_controller();
    let new = test_controller();
    let old_owner = old.owner();
    let new_owner = new.owner();
    let new_generation = new.generation();
    // The previous recording's controller may have advanced generations
    // before its queued update arrives at the shared state.
    let stale_generation = old.dismiss().max(new_generation + 3);
    assert!(stale_generation > new_generation);
    rt.update(move |capsule, _| {
        capsule
            .research
            .install(new.clone(), "new-recording", new_generation);
        assert!(capsule.apply_research_card(&CardUpdate {
            owner: new_owner,
            generation: new_generation,
            card: Some(Card {
                save: crate::meeting::research::SaveState::Ready,
                question: Some("New recording question".into()),
                status: working(),
            }),
        }));
        assert!(!capsule.apply_research_card(&CardUpdate {
            owner: old_owner,
            generation: stale_generation,
            card: Some(Card {
                save: crate::meeting::research::SaveState::Ready,
                question: Some("Old recording question".into()),
                status: CardStatus::Complete {
                    answer: "Stale answer.".into(),
                    sources: Vec::new(),
                    model: None,
                },
            }),
        }));
        let card = capsule.research.card().expect("new recording's card");
        assert_eq!(card.question.as_deref(), Some("New recording question"));
        assert!(matches!(card.status, CardStatus::Working { .. }));
        assert_eq!(capsule.research.generation(), new_generation);
        assert!(capsule.apply_research_card(&CardUpdate {
            owner: new_owner,
            generation: new_generation + 1,
            card: Some(Card {
                save: crate::meeting::research::SaveState::Ready,
                question: Some("New recording question".into()),
                status: CardStatus::Complete {
                    answer: "Fresh answer.".into(),
                    sources: Vec::new(),
                    model: None,
                },
            }),
        }));
    });
    frame_n(&mut rt, 4);
    assert_eq!(
        rt.elements()
            .into_iter()
            .find(|element| element.key.as_deref() == Some("research-answer"))
            .and_then(|element| element.text)
            .as_deref(),
        Some("Fresh answer.")
    );
}
