//! The research card attached to the recording capsule: the interpreted
//! question, a working state or final answer, and Close. It shares the
//! capsule's overlay window, corner, non-activating behavior, and capture
//! exclusion.

use rune::{El, ScrollSpec, Tx, col, row, text};
use rune_kit::ScrollBar as _;

use super::super::controls::{Paint, status_dot};
use super::Capsule;
use super::metrics::{CARD_PAD, PANEL_RADIUS, PANEL_WIDTH, RESEARCH_ANSWER_MAX_HEIGHT};
use crate::desktop::i18n::tr;
use crate::meeting::research::{CardStatus, CardUpdate, Failure, lab_enabled};
use std::sync::Arc;

#[derive(Default)]
pub(super) struct State {
    pub(super) card: Option<crate::meeting::research::Card>,
    pub(super) controller: Option<crate::meeting::research::Controller>,
    /// The recording this capsule's research belongs to, kept across a
    /// call-ended prompt hiding and restoring the same recording.
    meeting_id: Option<String>,
    /// The newest card-update generation applied here, so late callbacks from
    /// a dismissed or replaced request are ignored.
    generation: u64,
}

impl State {
    /// Stops any research work and discards the card without a callback.
    pub(super) fn stop(&mut self) {
        self.card = None;
        self.meeting_id = None;
        self.generation = 0;
        if let Some(controller) = self.controller.take() {
            controller.halt();
        }
    }

    /// Closes the card from its Close action, cancelling any in-flight
    /// request and keeping the meeting's research session for later.
    pub(super) fn dismiss(&mut self) {
        self.card = None;
        if let Some(controller) = &self.controller {
            self.generation = controller.dismiss();
        }
    }

    pub(super) fn is_for(&self, meeting_id: &str) -> bool {
        self.meeting_id.as_deref() == Some(meeting_id)
    }
}

impl Capsule {
    pub(super) fn dismiss_research(&mut self, tx: &mut Tx) {
        self.research.dismiss();
        self.stir(tx);
    }
}

/// Capsule key policy: only a dev macOS build with Labs › Meeting research
/// on needs capsule keys for Escape-to-close; stable builds and lab-off
/// keep the capsule's original non-key behavior. The lab descriptor already
/// restricts availability to macOS developer builds.
pub(super) fn capsule_key_policy() -> rune::KeyPolicy {
    if lab_enabled() {
        rune::KeyPolicy::OnDemand
    } else {
        rune::KeyPolicy::None
    }
}

/// Escape closes the research card while the capsule overlay has focus,
/// without closing the recording capsule itself. Inert while the lab is off.
pub(super) fn overlay_key(capsule: &mut Capsule, event: &rune::KeyEvent, tx: &mut Tx) -> bool {
    if lab_enabled()
        && event.key == rune::Key::Escape
        && matches!(
            capsule.state,
            super::State::Recording {
                stopping: false,
                ..
            }
        )
        && capsule.research.card.is_some()
    {
        capsule.dismiss_research(tx);
        true
    } else {
        false
    }
}

fn failure_copy(failure: Failure) -> String {
    match failure {
        Failure::NotRunning => tr("OpenCode isn't running").to_owned(),
        Failure::Outdated => tr("Update OpenCode 2 to use meeting research").to_owned(),
        Failure::SessionFailed => tr("Couldn't start the research session").to_owned(),
        Failure::RequestFailed => tr("The research request failed").to_owned(),
        Failure::WorkspaceUnavailable => tr("The research workspace isn't available").to_owned(),
        Failure::ModelFailed => tr("The research model couldn't answer").to_owned(),
        Failure::EmptyAnswer => tr("The research agent returned no answer").to_owned(),
        Failure::TimedOut => tr("Research took too long and stopped").to_owned(),
        Failure::SessionLost => tr("The research session disappeared").to_owned(),
        Failure::Cancelled => tr("Research was cancelled").to_owned(),
    }
}

fn close_button(p: Paint) -> El {
    super::stack::card_button(p, "research-close", tr("Close"), false, |c, tx| {
        c.dismiss_research(tx)
    })
}

/// Renders the active research card, if the lab is on and a card is shown.
pub(super) fn card(p: Paint, capsule: &Capsule) -> Option<El> {
    if !lab_enabled() {
        return None;
    }
    let shown = capsule.research.card.as_ref()?;
    let (fallback, dot, body, body_label) = match &shown.status {
        CardStatus::Working => {
            let copy = tr("Checking the meeting and workspace…").to_owned();
            let el = text(copy.clone())
                .key("research-working")
                .font(p.k.ty.text_small)
                .color(p.muted())
                .wrap()
                .a11y_hidden();
            (tr("Researching…"), p.accent(), el, copy)
        }
        CardStatus::Complete { answer } => {
            let answer = answer.trim().to_owned();
            let copy = answer.clone();
            let el = col()
                .key("research-answer-scroll")
                .w_full()
                .max_h(RESEARCH_ANSWER_MAX_HEIGHT)
                .shrink()
                .min_h(0.0)
                .scroll(ScrollSpec {
                    stick_bottom: false,
                })
                .scroll_bar_styled(rune_kit::ScrollBarStyle::scroll_view(p.k))
                .child(
                    text(answer)
                        .key("research-answer")
                        .font(p.k.ty.text_small)
                        .color(p.text())
                        .wrap()
                        .a11y_hidden(),
                );
            (tr("Research"), p.success(), el, copy)
        }
        CardStatus::Failed(failure) => {
            let copy = failure_copy(*failure);
            let el = text(copy.clone())
                .key("research-error")
                .font(p.k.ty.text_small)
                .color(p.danger())
                .wrap()
                .a11y_hidden();
            (tr("Research"), p.danger(), el, copy)
        }
    };
    let question = shown
        .question
        .as_deref()
        .map(str::trim)
        .filter(|question| !question.is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| fallback.to_owned());
    let label = format!("{question}. {body_label}");
    let header = row()
        .key("research-question-row")
        .w_full()
        .gap(8.0)
        .center_y()
        .child(status_dot(dot))
        .child(
            text(question)
                .key("research-question")
                .font(p.k.ty.ui_medium)
                .color(p.text())
                .max_lines(2)
                .wrap()
                .grow(1.0)
                .min_w(0.0)
                .a11y_hidden(),
        );
    let body = col()
        .key("research-body")
        .role("status")
        .label(label)
        .w_full()
        .gap(8.0)
        .child(header)
        .child(body);
    let actions = row()
        .key("research-actions")
        .w_full()
        .justify_end()
        .child(close_button(p));
    let body = col()
        .key("research-card")
        .role("group")
        .label(tr("Meeting research"))
        .w(PANEL_WIDTH)
        .padding(CARD_PAD)
        .gap(8.0)
        .radius(PANEL_RADIUS)
        .clip_rounded(PANEL_RADIUS)
        .hit()
        .child(body)
        .child(actions);
    Some(super::stack::card_shell(p, body))
}

/// Per-recording research wiring driven by the capsule's one-second tick:
/// creates the controller, installs its card callback, feeds transcript
/// observations with meeting metadata, and tears everything down on stop or
/// lab off.
#[derive(Default)]
pub(super) struct Ticker {
    controller: Option<crate::meeting::research::Controller>,
    installed: bool,
}

impl Ticker {
    /// Reconciles the controller with stopping and the lab gate before the
    /// transcript read; a read error never skips teardown.
    pub(super) fn sync(
        &mut self,
        handle: &rune::OverlayHandle<Capsule>,
        lab_on: bool,
        stopping: bool,
    ) {
        if stopping {
            if let Some(current) = self.controller.take() {
                current.halt();
            }
        } else if !lab_on && let Some(current) = &self.controller {
            current.lab_off();
        }
        if (!lab_on || stopping) && self.installed {
            uninstall(handle);
            self.installed = false;
        }
    }

    /// Feeds one transcript observation while the lab is on and the
    /// recording is live.
    pub(super) fn observe(
        &mut self,
        pill: &super::Pill,
        meeting_id: &str,
        entries: &[crate::meeting::TranscriptEntry],
    ) {
        let mut fresh = false;
        if self.controller.is_none() {
            let current = crate::meeting::research::Controller::new(
                Arc::new(crate::meeting::research::opencode::OpenCodeAgent::new()),
                card_callback(pill.handle.clone()),
            );
            current.prime(meeting_id, entries);
            self.controller = Some(current);
            fresh = true;
        }
        if !self.installed
            && let Some(current) = &self.controller
        {
            install(&pill.handle, current.clone(), meeting_id);
            self.installed = true;
        }
        if !fresh && let Some(current) = &self.controller {
            let title = pill
                .lock()
                .recording
                .as_ref()
                .map(|recording| recording.title.clone())
                .unwrap_or_default();
            let metadata = crate::meeting::research::load_metadata(meeting_id, &title);
            current.observe(
                meeting_id,
                entries,
                &metadata,
                true,
                std::time::Instant::now(),
            );
        }
    }

    /// Tears down the overlay controller and card when the recording loop
    /// exits.
    pub(super) fn stop(&mut self, handle: &rune::OverlayHandle<Capsule>) {
        if self.installed {
            uninstall(handle);
            self.installed = false;
        }
        if let Some(controller) = self.controller.take() {
            controller.halt();
        }
    }
}

/// Wires the capsule's live controller and card callback for one recording.
/// The controller runs every OpenCode request off the UI thread.
pub(super) fn install(
    handle: &rune::OverlayHandle<Capsule>,
    controller: crate::meeting::research::Controller,
    meeting_id: &str,
) {
    let current = controller.clone();
    let meeting_id = meeting_id.to_owned();
    let generation = controller.generation();
    handle.update(move |capsule, _| {
        capsule.research.controller = Some(current);
        capsule.research.meeting_id = Some(meeting_id);
        capsule.research.generation = generation;
        capsule.research.card = None;
    });
}

/// Removes the live controller and card when the lab turns off or the
/// recording stops, clearing the capsule on the UI thread.
pub(super) fn uninstall(handle: &rune::OverlayHandle<Capsule>) {
    handle.update(|capsule, tx| {
        capsule.research.controller = None;
        capsule.research.meeting_id = None;
        capsule.research.generation = 0;
        if capsule.research.card.take().is_some() {
            capsule.stir(tx);
        }
    });
}

impl Capsule {
    /// Applies a research card update only while this recording's research
    /// controller is installed, the capsule has not stopped, and the update is
    /// not older than the newest generation applied here.
    pub(super) fn apply_research_card(&mut self, update: &CardUpdate) -> bool {
        if self.research.controller.is_none()
            || self.research.meeting_id.is_none()
            || update.generation < self.research.generation
        {
            return false;
        }
        let live = match &self.state {
            super::State::Recording {
                stopping: false, ..
            } => true,
            // The pill may be hidden while its recording continues (the
            // call-ended prompt or the indicator setting); updates still land.
            super::State::Empty => true,
            _ => false,
        };
        if live {
            self.research.generation = update.generation;
            self.research.card = update.card.clone();
            true
        } else {
            false
        }
    }
}

/// Builds the callback that updates the recording capsule's card from the
/// research controller, ignoring stale updates once the capsule stopped or
/// the request was dismissed or replaced.
pub(super) fn card_callback(
    handle: rune::OverlayHandle<Capsule>,
) -> Arc<dyn Fn(CardUpdate) + Send + Sync> {
    Arc::new(move |update| {
        handle.update(move |capsule, tx| {
            if capsule.apply_research_card(&update) {
                capsule.stir(tx);
            }
        });
    })
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::super::metrics::RESEARCH_CARD_MAX_HEIGHT;

    use rune::Runtime;

    use super::*;
    use crate::app_settings::MeetingIndicatorCorner;
    use crate::meeting::research::LabGuard;
    use crate::rune_ui::meeting_capsules::recording_switches;
    use crate::rune_ui::meeting_capsules::tests::runtime;
    use crate::rune_ui::meeting_capsules::{Kind, Recording};

    fn live_recording() -> Kind {
        Kind::Recording(Recording {
            id: "research-meeting".into(),
            title: "Design sync".into(),
            started: Instant::now() - Duration::from_secs(30),
            automatic: false,
            warning: None,
        })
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
        let (mut rt, _, _) = runtime(
            live_recording(),
            false,
            true,
            recording_switches::fixed_window_with(
                0.0,
                super::super::metrics::WindowLabs {
                    radar: false,
                    research: true,
                },
            ),
        );
        rt.update(|capsule, _| {
            capsule.research.card = Some(crate::meeting::research::Card {
                question: Some("What did we decide about pricing?".into()),
                status: crate::meeting::research::CardStatus::Working,
            });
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
            body.accessible_name
                .as_deref()
                .is_some_and(|name| name.contains("pricing")
                    && name.contains("Checking the meeting and workspace")),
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
        assert!(rt.state.research.card.is_none());
        assert!(rt.find("research-card").is_none());
    }

    #[test]
    fn a_long_answer_scrolls_inside_a_bounded_card_in_every_corner() {
        let _lab = LabGuard::enable();
        let answer = (0..40)
            .map(|index| format!("Line {index}: the answer continues with details."))
            .collect::<Vec<_>>()
            .join("\n");
        let size = recording_switches::fixed_window_with(
            0.0,
            super::super::metrics::WindowLabs {
                radar: false,
                research: true,
            },
        );
        for corner in [
            MeetingIndicatorCorner::TopLeft,
            MeetingIndicatorCorner::TopRight,
            MeetingIndicatorCorner::BottomLeft,
            MeetingIndicatorCorner::BottomRight,
        ] {
            let (mut rt, _, _) = runtime(live_recording(), false, true, size);
            rt.update(|capsule, _| {
                capsule.corner = corner;
                capsule.research.card = Some(crate::meeting::research::Card {
                    question: Some("What is the full plan?".into()),
                    status: crate::meeting::research::CardStatus::Complete {
                        answer: answer.clone(),
                    },
                });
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
        let (mut rt, _, _) = runtime(
            live_recording(),
            false,
            true,
            recording_switches::fixed_window_with(
                0.0,
                super::super::metrics::WindowLabs {
                    radar: false,
                    research: true,
                },
            ),
        );
        rt.update(|capsule, _| {
            capsule.research.card = Some(crate::meeting::research::Card {
                question: Some("Why is it down?".into()),
                status: crate::meeting::research::CardStatus::Failed(
                    crate::meeting::research::Failure::NotRunning,
                ),
            });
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
        let (mut rt_off, _, _) = runtime(
            live_recording(),
            false,
            true,
            recording_switches::fixed_window_with(
                0.0,
                super::super::metrics::WindowLabs {
                    radar: false,
                    research: true,
                },
            ),
        );
        rt_off.update(|capsule, _| {
            capsule.research.card = Some(crate::meeting::research::Card {
                question: Some("Should stay hidden".into()),
                status: crate::meeting::research::CardStatus::Working,
            });
        });
        frame_n(&mut rt_off, 8);
        assert!(rt_off.find("research-card").is_none());
    }

    #[test]
    fn card_header_falls_back_to_researching_only_while_working() {
        let _lab = LabGuard::enable();
        let size = recording_switches::fixed_window_with(
            0.0,
            super::super::metrics::WindowLabs {
                radar: false,
                research: true,
            },
        );
        let (mut rt, _, _) = runtime(live_recording(), false, true, size);
        let header = |rt: &Runtime<Capsule>| {
            rt.elements()
                .into_iter()
                .find(|element| element.key.as_deref() == Some("research-question"))
                .and_then(|element| element.text)
        };
        rt.update(|capsule, _| {
            capsule.research.card = Some(crate::meeting::research::Card {
                question: None,
                status: crate::meeting::research::CardStatus::Working,
            });
        });
        frame_n(&mut rt, 8);
        assert_eq!(header(&rt).as_deref(), Some("Researching…"));

        rt.update(|capsule, _| {
            capsule.research.card = Some(crate::meeting::research::Card {
                question: None,
                status: crate::meeting::research::CardStatus::Complete {
                    answer: "The answer.".into(),
                },
            });
        });
        frame_n(&mut rt, 4);
        assert_eq!(header(&rt).as_deref(), Some("Research"));

        rt.update(|capsule, _| {
            capsule.research.card = Some(crate::meeting::research::Card {
                question: None,
                status: crate::meeting::research::CardStatus::Failed(
                    crate::meeting::research::Failure::NotRunning,
                ),
            });
        });
        frame_n(&mut rt, 4);
        assert_eq!(header(&rt).as_deref(), Some("Research"));

        rt.update(|capsule, _| {
            capsule.research.card = Some(crate::meeting::research::Card {
                question: Some("What is the plan?".into()),
                status: crate::meeting::research::CardStatus::Complete {
                    answer: "The answer.".into(),
                },
            });
        });
        frame_n(&mut rt, 4);
        assert_eq!(header(&rt).as_deref(), Some("What is the plan?"));
    }

    fn research_size() -> (f32, f32) {
        recording_switches::fixed_window_with(
            0.0,
            super::super::metrics::WindowLabs {
                radar: false,
                research: true,
            },
        )
    }

    fn test_controller() -> crate::meeting::research::Controller {
        crate::meeting::research::Controller::new(
            Arc::new(crate::meeting::research::opencode::OpenCodeAgent::new()),
            Arc::new(|_| {}),
        )
    }

    fn controller_at_generation(controller: &crate::meeting::research::Controller) -> u64 {
        assert!(!controller.observe(
            "research-meeting",
            &[],
            &crate::meeting::research::MeetingMetadata::default(),
            false,
            Instant::now(),
        ));
        controller.generation()
    }

    #[test]
    fn old_card_callbacks_are_ignored_after_stopping_or_leaving_recording() {
        let _lab = LabGuard::enable();
        let size = research_size();
        let (mut rt, _, _) = runtime(live_recording(), false, true, size);
        let controller = test_controller();
        let generation = controller_at_generation(&controller);
        rt.update(move |capsule, _| {
            capsule.research.controller = Some(controller.clone());
            capsule.research.meeting_id = Some("research-meeting".into());
            capsule.research.generation = generation;
            capsule.research.card = Some(crate::meeting::research::Card {
                question: Some("Old".into()),
                status: crate::meeting::research::CardStatus::Working,
            });
        });
        frame_n(&mut rt, 2);
        assert!(rt.find("research-card").is_some());
        rt.update(move |capsule, tx| {
            assert!(capsule.apply_research_card(&CardUpdate {
                generation: generation + 1,
                card: Some(crate::meeting::research::Card {
                    question: Some("Live".into()),
                    status: crate::meeting::research::CardStatus::Working,
                }),
            }));
            capsule.mark_stopping();
            assert!(
                capsule.research.card.is_none(),
                "stopping clears immediately"
            );
            assert!(!capsule.apply_research_card(&CardUpdate {
                generation: generation + 2,
                card: Some(crate::meeting::research::Card {
                    question: Some("Late".into()),
                    status: crate::meeting::research::CardStatus::Complete {
                        answer: "Stale answer".into(),
                    },
                }),
            }));
            assert!(capsule.research.card.is_none());
            capsule.capture_stopped();
            assert!(!capsule.apply_research_card(&CardUpdate {
                generation: generation + 3,
                card: Some(crate::meeting::research::Card {
                    question: Some("Later".into()),
                    status: crate::meeting::research::CardStatus::Working,
                }),
            }));
            assert!(capsule.research.card.is_none());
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
        let generation = controller_at_generation(&controller);
        rt.update(move |capsule, tx| {
            capsule.research.controller = Some(controller.clone());
            capsule.research.meeting_id = Some("research-meeting".into());
            capsule.research.generation = generation;
            assert!(capsule.apply_research_card(&CardUpdate {
                generation,
                card: Some(crate::meeting::research::Card {
                    question: Some("Still recording?".into()),
                    status: crate::meeting::research::CardStatus::Working,
                }),
            }));
            // The call-ended prompt hides the pill; research must survive.
            capsule.close();
            capsule.stir(tx);
        });
        assert!(
            rt.state.research.card.is_some(),
            "call-ended hide must not clear the research card"
        );
        assert!(
            rt.state.research.controller.is_some(),
            "call-ended hide must not halt the controller"
        );
        // A completion arriving while hidden still lands.
        rt.update(|capsule, _| {
            assert!(capsule.apply_research_card(&CardUpdate {
                generation: generation + 1,
                card: Some(crate::meeting::research::Card {
                    question: Some("Still recording?".into()),
                    status: crate::meeting::research::CardStatus::Complete {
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
        assert!(rt.state.research.card.is_some());
        // Only an actual stop clears it.
        rt.update(|capsule, _| capsule.mark_stopping());
        assert!(rt.state.research.card.is_none());
        assert!(rt.state.research.controller.is_none());
    }

    #[test]
    fn close_and_new_trigger_reject_stale_completion_updates() {
        let _lab = LabGuard::enable();
        let size = research_size();
        let (mut rt, _, _) = runtime(live_recording(), false, true, size);
        let controller = test_controller();
        let generation = controller_at_generation(&controller);
        rt.update(move |capsule, _| {
            capsule.research.controller = Some(controller.clone());
            capsule.research.meeting_id = Some("research-meeting".into());
            capsule.research.generation = generation;
            capsule.research.card = Some(crate::meeting::research::Card {
                question: Some("Old".into()),
                status: crate::meeting::research::CardStatus::Working,
            });
        });

        // Close invalidates a completion that was already on its way.
        rt.update(|capsule, tx| capsule.dismiss_research(tx));
        assert!(rt.state.research.card.is_none());
        let closed_generation = rt.state.research.generation;
        assert!(closed_generation > generation);
        rt.update(move |capsule, _| {
            assert!(!capsule.apply_research_card(&CardUpdate {
                generation,
                card: Some(crate::meeting::research::Card {
                    question: Some("Old".into()),
                    status: crate::meeting::research::CardStatus::Complete {
                        answer: "Too late".into(),
                    },
                }),
            }));
            assert!(capsule.research.card.is_none());
        });

        // A new trigger's Working card is not overwritten by an older completion.
        rt.update(move |capsule, _| {
            let new_generation = closed_generation + 2;
            assert!(capsule.apply_research_card(&CardUpdate {
                generation: new_generation,
                card: Some(crate::meeting::research::Card {
                    question: Some("New".into()),
                    status: crate::meeting::research::CardStatus::Working,
                }),
            }));
            assert!(!capsule.apply_research_card(&CardUpdate {
                generation: closed_generation + 1,
                card: Some(crate::meeting::research::Card {
                    question: Some("Old".into()),
                    status: crate::meeting::research::CardStatus::Complete {
                        answer: "Stale".into(),
                    },
                }),
            }));
            let card = capsule.research.card.as_ref().unwrap();
            assert_eq!(card.question.as_deref(), Some("New"));
            assert!(matches!(
                card.status,
                crate::meeting::research::CardStatus::Working
            ));
        });
    }

    #[test]
    fn escape_closes_the_focused_research_card_without_closing_the_recording() {
        let _lab = LabGuard::enable();
        let size = research_size();
        let (mut rt, _, _) = runtime(live_recording(), false, true, size);
        rt.on_key = Some(super::overlay_key);
        rt.update(|capsule, _| {
            capsule.research.card = Some(crate::meeting::research::Card {
                question: Some("Close me?".into()),
                status: crate::meeting::research::CardStatus::Working,
            });
        });
        frame_n(&mut rt, 8);
        assert!(rt.find("research-card").is_some());
        rt.key(rune::KeyEvent {
            key: rune::Key::Escape,
            mods: rune::Mods::default(),
        });
        frame_n(&mut rt, 2);
        assert!(rt.state.research.card.is_none());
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
            capsule.research.card = Some(crate::meeting::research::Card {
                question: Some("Stay open?".into()),
                status: crate::meeting::research::CardStatus::Working,
            });
        });
        frame_n(&mut rt, 4);
        assert_eq!(super::capsule_key_policy(), rune::KeyPolicy::None);
        rt.key(rune::KeyEvent {
            key: rune::Key::Escape,
            mods: rune::Mods::default(),
        });
        frame_n(&mut rt, 2);
        assert!(
            rt.state.research.card.is_some(),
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
        assert!(rt.state.research.card.is_none());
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
        let size = recording_switches::fixed_window_with(
            0.0,
            super::super::metrics::WindowLabs {
                radar: false,
                research: true,
            },
        );
        let (mut rt, _, _) = runtime(live_recording(), false, true, size);
        rt.update(|capsule, _| {
            capsule.research.card = Some(crate::meeting::research::Card {
                question: Some("Private?".into()),
                status: crate::meeting::research::CardStatus::Working,
            });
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
        let base = recording_switches::fixed_window_with(
            0.0,
            super::super::metrics::WindowLabs {
                radar: false,
                research: false,
            },
        );
        let with_research = recording_switches::fixed_window_with(
            0.0,
            super::super::metrics::WindowLabs {
                radar: false,
                research: true,
            },
        );
        assert!(
            with_research.1 >= base.1 + super::super::metrics::RESEARCH_WINDOW_EXTRA - 0.5,
            "{with_research:?} vs {base:?}"
        );
        let (mut rt, _, _) = runtime(live_recording(), false, true, with_research);
        rt.update(|capsule, _| {
            capsule.research.card = Some(crate::meeting::research::Card {
                question: Some("Temporary".into()),
                status: crate::meeting::research::CardStatus::Working,
            });
        });
        frame_n(&mut rt, 8);
        assert!(rt.find("research-card").is_some());
        rt.update(|capsule, _| capsule.capture_stopped());
        frame_n(&mut rt, 8);
        assert!(rt.state.research.card.is_none());
        assert!(rt.find("research-card").is_none());
    }
}
