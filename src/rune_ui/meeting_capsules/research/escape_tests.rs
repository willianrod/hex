use std::time::Instant;

use super::super::metrics::call_ended_window_size;
use super::super::tests::runtime;
use super::super::{Kind, State};
use super::test_support::{frame_n, live_recording, research_size, test_controller, working};
use crate::meeting::research::{Card, CardUpdate, LabGuard};

#[test]
fn capsule_keys_are_dev_capable_and_escape_is_inert_while_off() {
    let size = research_size();
    let (mut rt, _, _) = runtime(live_recording(), false, true, size);
    rt.on_key = Some(super::overlay_key);
    rt.update(|capsule, _| {
        capsule.research.set_card(Some(Card {
            save: crate::meeting::research::SaveState::Ready,
            question: Some("Stay open?".into()),
            status: working(),
        }));
    });
    frame_n(&mut rt, 4);
    #[cfg(target_os = "macos")]
    assert_eq!(
        super::capsule_key_policy(),
        rune::KeyPolicy::OnDemand,
        "dev macOS builds keep the capsules key-capable from launch so enabling the lab later works"
    );
    #[cfg(target_os = "windows")]
    assert_eq!(
        super::capsule_key_policy(),
        rune::KeyPolicy::None,
        "dev Windows builds keep the capsules non-activating while the lab is off"
    );
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    assert_eq!(
        super::capsule_key_policy(),
        rune::KeyPolicy::None,
        "other OSes never request capsule keys"
    );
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
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    assert_eq!(
        super::capsule_key_policy(),
        rune::KeyPolicy::OnDemand,
        "a dev macOS or Windows build with the lab on makes the capsules key-capable"
    );
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    assert_eq!(super::capsule_key_policy(), rune::KeyPolicy::None);
    rt.key(rune::KeyEvent {
        key: rune::Key::Escape,
        mods: rune::Mods::default(),
    });
    frame_n(&mut rt, 2);
    assert!(rt.state.research.card().is_none());
}

#[test]
fn stable_builds_never_request_capsule_keys() {
    let _lab = LabGuard::enable();
    let _stable = crate::dev_build::pretend_stable();
    assert_eq!(super::capsule_key_policy(), rune::KeyPolicy::None);
}

#[test]
fn escape_closes_the_card_from_the_call_ended_notice_too() {
    let _lab = LabGuard::enable();
    let size = call_ended_window_size();
    let (mut rt, _, _) = runtime(live_recording(), false, true, size);
    rt.on_key = Some(super::overlay_key);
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
                question: Some("Call ended?".into()),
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
    assert!(rt.find("research-card").is_some());
    rt.key(rune::KeyEvent {
        key: rune::Key::Escape,
        mods: rune::Mods::default(),
    });
    frame_n(&mut rt, 4);
    assert!(rt.state.research.card().is_none());
    assert!(rt.find("research-card").is_none());
    assert!(
        matches!(rt.state.state, State::CallEnded { .. }),
        "Escape dismisses the card, not the call-ended notice"
    );
}

#[test]
fn research_card_is_visible_without_the_recording_indicator() {
    let _lab = LabGuard::enable();
    let mut model = super::super::PillModel::default();
    model.apply(
        &crate::meeting::watcher::ControllerEvent::RecordingStarted {
            id: "research-meeting".into(),
            title: "Design sync".into(),
            automatic: false,
            app: "Zoom".into(),
            application: None,
        },
        Instant::now(),
    );
    assert!(
        model.visible(false, false).is_none(),
        "no indicator and no card shows nothing"
    );
    let visible = model
        .visible(false, true)
        .expect("card-only recording window");
    assert_eq!(visible.recording().id, "research-meeting");
    assert!(visible.card_only());
    let visible = model.visible(true, true).expect("recording pill with card");
    assert_eq!(visible.recording().id, "research-meeting");
    assert!(!visible.card_only());

    let (mut rt, _, _) = runtime(live_recording(), false, true, research_size());
    rt.update(|capsule, _| {
        capsule.card_only = true;
        capsule.research.set_card(Some(Card {
            save: crate::meeting::research::SaveState::Ready,
            question: Some("Visible without indicator?".into()),
            status: working(),
        }));
    });
    frame_n(&mut rt, 8);
    assert!(rt.find("research-card").is_some());
    assert!(
        rt.find("pill").is_none(),
        "the card-only capsule does not draw the recording indicator"
    );
}

#[test]
fn escape_research_closes_card_after_lab_enabled_following_launch() {
    let (mut rt, _, _) = runtime(live_recording(), false, true, research_size());
    rt.update(|capsule, _| {
        capsule.research.set_card(Some(Card {
            save: crate::meeting::research::SaveState::Ready,
            question: Some("Host escape?".into()),
            status: working(),
        }));
    });
    let _lab = LabGuard::enable();
    rt.update(|capsule, tx| assert!(capsule.escape_research(tx)));
    assert!(rt.state.research.card().is_none());
    assert!(matches!(rt.state.state, State::Recording { .. }));
}
