//! The capsule's single accent Primary across a combined research card and
//! call-ended notice, and beside a Radar alert.

use super::super::Kind;
use super::super::metrics::{WindowLabs, call_ended_window_size};
use super::super::recording_switches;
use super::super::stack::{AccentOwner, CardEmphasis};
use super::super::tests::runtime;
use super::test_support::{frame_n, live_recording, research_size, test_controller};
use crate::meeting::radar::RadarAlert;
use crate::meeting::research::{Card, CardStatus, CardUpdate, Failure, LabGuard, SaveState};

struct RadarGuard(#[allow(dead_code)] crate::labs::MeetingRadarLabGuard);

impl RadarGuard {
    fn enable() -> Self {
        crate::meeting::radar::set_playback_muted(false);
        Self(crate::labs::MeetingRadarLabGuard::enable())
    }
}

impl Drop for RadarGuard {
    fn drop(&mut self) {
        crate::meeting::radar::set_playback_muted(false);
    }
}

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

#[test]
fn radar_keeps_the_one_accent_when_research_has_no_enabled_primary() {
    let _lab = LabGuard::enable();
    let (mut rt, _, _) = runtime(live_recording(), false, true, research_size());
    let complete = CardStatus::Complete {
        answer: "We chose the annual plan.".into(),
        model: None,
        sources: Vec::new(),
    };
    let set = |rt: &mut rune::Runtime<super::super::Capsule>, card: Card, meeting: bool| {
        rt.update(|capsule, _| {
            capsule
                .research
                .set_meeting_id(meeting.then_some("research-meeting"));
            capsule.research.set_card(Some(card));
        });
    };
    set(
        &mut rt,
        Card {
            save: SaveState::Ready,
            question: Some("What did we decide?".into()),
            status: complete.clone(),
        },
        true,
    );
    let primary = super::card::has_primary(&rt.state);
    assert!(primary, "a complete Save with a meeting owns the accent");
    assert_eq!(
        AccentOwner::for_stack(false, primary, true),
        AccentOwner::Research
    );
    assert_eq!(AccentOwner::Research.radar(), CardEmphasis::Secondary);

    for (name, status, save) in [
        (
            "working",
            CardStatus::Working {
                progress: Default::default(),
                answer: String::new(),
            },
            SaveState::Ready,
        ),
        (
            "failed",
            CardStatus::Failed(Failure::NotRunning),
            SaveState::Ready,
        ),
        ("saving", complete.clone(), SaveState::Saving),
        ("saved", complete.clone(), SaveState::Saved),
    ] {
        set(
            &mut rt,
            Card {
                save,
                question: Some("What did we decide?".into()),
                status: status.clone(),
            },
            true,
        );
        let primary = super::card::has_primary(&rt.state);
        assert!(
            !primary,
            "{name}: a card with no enabled Save must not claim the accent"
        );
        assert_eq!(
            AccentOwner::for_stack(false, primary, true),
            AccentOwner::Radar,
            "{name}: Radar keeps the one accent"
        );
        assert_eq!(AccentOwner::Radar.radar(), CardEmphasis::Primary);
        assert_eq!(AccentOwner::Radar.research(), CardEmphasis::Secondary);
    }

    // A complete card without a meeting to save to also leaves the accent to Radar.
    set(
        &mut rt,
        Card {
            save: SaveState::Ready,
            question: Some("What did we decide?".into()),
            status: complete,
        },
        false,
    );
    let primary = super::card::has_primary(&rt.state);
    assert!(!primary);
    assert_eq!(
        AccentOwner::for_stack(false, primary, true),
        AccentOwner::Radar
    );
}

#[test]
fn radar_card_keeps_the_one_accent_when_research_has_no_enabled_primary() {
    let _lab = LabGuard::enable();
    let _radar = RadarGuard::enable();
    let size = recording_switches::fixed_window_with(
        0.0,
        WindowLabs {
            radar: true,
            research: true,
        },
    );
    let (mut rt, _, _) = runtime(live_recording(), false, true, size);
    let kit = rune_theme_opencode::kit(true);
    let accent = kit.c.bg_contrast;
    let complete = CardStatus::Complete {
        answer: "We chose the annual plan.".into(),
        model: None,
        sources: Vec::new(),
    };
    rt.update(|capsule, _| {
        capsule.research.set_meeting_id(Some("research-meeting"));
        capsule.radar.show(RadarAlert {
            term: "Phoenix".into(),
            speaker: Some("Alex".into()),
            context: "Alex asked whether Phoenix is ready to merge.".into(),
            via_jev: false,
        });
        capsule.research.set_card(Some(Card {
            save: SaveState::Ready,
            question: Some("What did we decide?".into()),
            status: complete.clone(),
        }));
    });
    frame_n(&mut rt, 8);
    let fill = |rt: &rune::Runtime<super::super::Capsule>, key: &str| {
        rt.elements()
            .into_iter()
            .find(|element| element.key.as_deref() == Some(key))
            .unwrap_or_else(|| panic!("missing {key}"))
            .fill
    };
    // With an enabled Save, the research card owns the accent and Radar is neutral.
    assert_eq!(fill(&rt, "research-save"), accent);
    assert_ne!(fill(&rt, "radar-open"), accent);

    // Working and failed cards cannot render an enabled Save: Radar keeps the accent.
    for (name, status, save) in [
        (
            "working",
            CardStatus::Working {
                progress: Default::default(),
                answer: String::new(),
            },
            SaveState::Ready,
        ),
        (
            "failed",
            CardStatus::Failed(Failure::NotRunning),
            SaveState::Ready,
        ),
        ("saved", complete.clone(), SaveState::Saved),
    ] {
        rt.update(|capsule, _| {
            capsule.research.set_card(Some(Card {
                save,
                question: Some("What did we decide?".into()),
                status: status.clone(),
            }));
        });
        frame_n(&mut rt, 8);
        assert_eq!(
            fill(&rt, "radar-open"),
            accent,
            "{name}: Radar owns the one accent"
        );
        assert_ne!(
            fill(&rt, "research-save"),
            accent,
            "{name}: a disabled or saved research action is not the accent"
        );
    }
}
