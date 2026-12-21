//! The capsule's single accent Primary across a combined research card and
//! call-ended notice.

use super::super::Kind;
use super::super::metrics::call_ended_window_size;
use super::super::tests::runtime;
use super::test_support::{frame_n, live_recording, test_controller};
use crate::meeting::research::{Card, CardStatus, CardUpdate, LabGuard};

#[test]
fn call_ended_notice_owns_the_one_accent_over_the_research_card() {
    let _lab = LabGuard::enable();
    let size = call_ended_window_size();
    let (mut rt, _, _) = runtime(live_recording(), false, true, size);
    let controller = test_controller();
    let generation = controller.generation();
    let owner = controller.owner();
    rt.update(move |capsule, _| {
        capsule
            .research
            .install(controller.clone(), "research-meeting", generation);
        assert!(capsule.apply_research_card(&CardUpdate {
            owner,
            generation,
            card: Some(Card {
                save: crate::meeting::research::SaveState::Ready,
                question: Some("Still here?".into()),
                status: CardStatus::Complete {
                    answer: "Yes.".into(),
                    sources: Vec::new(),
                    model: None,
                },
            }),
        }));
    });
    frame_n(&mut rt, 8);
    let kit = rune_theme_opencode::kit(true);
    // Before the call-ended notice arrives, the research card alone keeps
    // Save as the capsule's Primary action.
    let before = rt.elements();
    let save = before
        .iter()
        .find(|element| element.key.as_deref() == Some("research-save"))
        .unwrap();
    assert_eq!(save.fill, kit.c.bg_contrast);

    rt.update(|capsule, tx| {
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
    let elements = rt.elements();
    let fill = |key: &str| {
        elements
            .iter()
            .find(|element| element.key.as_deref() == Some(key))
            .unwrap_or_else(|| panic!("missing {key}"))
            .fill
    };
    assert_eq!(fill("stop-meeting"), kit.c.bg_contrast);
    assert_ne!(fill("keep-recording"), kit.c.bg_contrast);
    assert_ne!(
        fill("research-save"),
        kit.c.bg_contrast,
        "the research card's Save is demoted while call-ended Stop owns the accent"
    );
    assert_eq!(fill("research-save"), fill("keep-recording"));
}
