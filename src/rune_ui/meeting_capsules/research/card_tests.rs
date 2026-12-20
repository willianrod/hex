use std::time::Duration;

use rune::Runtime;

use super::super::Capsule;
use super::super::metrics::{
    CARD_PAD, COPIED_FEEDBACK, RESEARCH_ANSWER_MAX_HEIGHT, RESEARCH_CARD_MAX_HEIGHT,
};
use super::super::tests::runtime;
use super::test_support::{frame_n, live_recording, research_size, tap};
use crate::app_settings::MeetingIndicatorCorner;
use crate::meeting::research::{Card, CardStatus, Failure, LabGuard, Progress, ResearchSource};

fn element(rt: &Runtime<Capsule>, key: &str) -> rune::ElementInfo {
    rt.elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some(key))
        .unwrap_or_else(|| panic!("missing {key}"))
}

fn working(progress: Progress, answer: &str) -> Card {
    Card {
        save: crate::meeting::research::SaveState::Ready,
        question: Some("What did we decide?".into()),
        status: CardStatus::Working {
            progress,
            answer: answer.into(),
        },
    }
}

#[test]
fn live_progress_is_its_own_status_role_while_the_answer_streams_separately() {
    let _lab = LabGuard::enable();
    let (mut rt, _, _) = runtime(live_recording(), false, true, research_size());
    rt.update(|capsule, _| {
        capsule
            .research
            .set_card(Some(working(Progress::ReadingWorkspace, "")));
    });
    frame_n(&mut rt, 8);
    let status = element(&rt, "research-status");
    assert_eq!(status.role, "status");
    assert_eq!(
        status.accessible_name.as_deref(),
        Some("Reading the workspace…")
    );
    assert_eq!(
        element(&rt, "research-working").text.as_deref(),
        Some("Reading the workspace…")
    );
    let copy = element(&rt, "research-copy");
    assert_eq!(copy.role, "button");
    assert_eq!(copy.accessible_name.as_deref(), Some("Copy"));
    assert!(copy.disabled, "Copy waits for the completed answer");
    assert!(rt.find("research-answer").is_none());
    tap(&mut rt, "research-copy");
    assert!(rt.copy_request.is_none());

    rt.update(|capsule, _| {
        capsule
            .research
            .set_card(Some(working(Progress::WritingAnswer, "First chunk")));
    });
    frame_n(&mut rt, 4);
    let status = element(&rt, "research-status");
    assert_eq!(
        status.accessible_name.as_deref(),
        Some("Writing the answer…"),
        "live status announces only the activity, not the growing answer"
    );
    let answer = element(&rt, "research-answer");
    assert_eq!(answer.text.as_deref(), Some("First chunk"));
    assert_ne!(answer.role, "status");

    rt.update(|capsule, _| {
        capsule.research.set_card(Some(working(
            Progress::WritingAnswer,
            "First chunk and the rest of the streamed answer",
        )));
    });
    frame_n(&mut rt, 4);
    let status = element(&rt, "research-status");
    assert_eq!(
        status.accessible_name.as_deref(),
        Some("Writing the answer…")
    );
    assert!(
        !status
            .accessible_name
            .as_deref()
            .unwrap()
            .contains("First chunk")
    );
    assert_eq!(
        element(&rt, "research-answer").text.as_deref(),
        Some("First chunk and the rest of the streamed answer")
    );
}

#[test]
fn sources_render_compactly_and_links_open_only_on_click_through_the_browser_path() {
    let _lab = LabGuard::enable();
    let (mut rt, _, _) = runtime(live_recording(), false, true, research_size());
    rt.update(|capsule, _| {
        capsule.research.set_card(Some(Card {
            save: crate::meeting::research::SaveState::Ready,
            question: Some("Where is the plan?".into()),
            status: CardStatus::Complete {
                answer: "In Confluence.".into(),
                model: None,
                sources: vec![
                    ResearchSource {
                        service: "Confluence".into(),
                        title: "Launch plan".into(),
                        link: Some("https://example.com/launch".into()),
                    },
                    ResearchSource {
                        service: "Workspace".into(),
                        title: "docs/plan.md".into(),
                        link: None,
                    },
                ],
            },
        }));
    });
    frame_n(&mut rt, 8);
    assert_eq!(
        element(&rt, "research-sources-heading").text.as_deref(),
        Some("Sources")
    );
    let link = element(&rt, "research-source-0");
    assert_eq!(link.role, "link");
    assert_eq!(
        link.accessible_name.as_deref(),
        Some("Open Confluence: Launch plan in browser")
    );
    assert!(link.focusable);
    assert_eq!(
        element(&rt, "research-source-label-0").text.as_deref(),
        Some("Confluence: Launch plan")
    );
    let static_row = element(&rt, "research-source-1");
    assert_ne!(static_row.role, "link");
    assert!(!static_row.focusable);
    assert_eq!(
        element(&rt, "research-source-label-1").text.as_deref(),
        Some("Workspace: docs/plan.md")
    );
    assert!(
        rt.take_url_requests().is_empty(),
        "Hex never opens or fetches a source link on render"
    );
    tap(&mut rt, "research-source-0");
    assert_eq!(rt.take_url_requests(), vec!["https://example.com/launch"]);
    tap(&mut rt, "research-source-1");
    assert!(rt.take_url_requests().is_empty());

    // No sources omits the section entirely.
    rt.update(|capsule, _| {
        capsule.research.set_card(Some(Card {
            save: crate::meeting::research::SaveState::Ready,
            question: Some("Empty?".into()),
            status: CardStatus::Complete {
                answer: "No sources were needed.".into(),
                model: None,
                sources: Vec::new(),
            },
        }));
    });
    frame_n(&mut rt, 4);
    assert!(rt.find("research-sources").is_none());

    // Unparsed source text stays readable in the answer.
    rt.update(|capsule, _| {
        capsule.research.set_card(Some(Card {
            save: crate::meeting::research::SaveState::Ready,
            question: Some("Unparsed?".into()),
            status: CardStatus::Complete {
                answer: "The answer.\n\nSources:\n- not a source line".into(),
                model: None,
                sources: Vec::new(),
            },
        }));
    });
    frame_n(&mut rt, 4);
    assert_eq!(
        element(&rt, "research-answer").text.as_deref(),
        Some("The answer.\n\nSources:\n- not a source line")
    );
    assert!(rt.find("research-sources").is_none());
}

#[test]
fn copy_is_enabled_after_completion_copies_the_readable_payload_and_shows_feedback() {
    let _lab = LabGuard::enable();
    let (mut rt, _, _) = runtime(live_recording(), false, true, research_size());
    rt.update(|capsule, _| {
        capsule.research.set_card(Some(Card {
            save: crate::meeting::research::SaveState::Ready,
            question: Some("What did we decide?".into()),
            status: CardStatus::Complete {
                answer: "We chose the annual plan.".into(),
                model: None,
                sources: vec![
                    ResearchSource {
                        service: "Confluence".into(),
                        title: "Launch plan".into(),
                        link: Some("https://example.com/launch".into()),
                    },
                    ResearchSource {
                        service: "Workspace".into(),
                        title: "docs/plan.md".into(),
                        link: None,
                    },
                ],
            },
        }));
    });
    frame_n(&mut rt, 8);
    let copy = element(&rt, "research-copy");
    assert!(!copy.disabled);
    assert_eq!(copy.accessible_name.as_deref(), Some("Copy"));
    assert_eq!(
        element(&rt, "research-close").accessible_name.as_deref(),
        Some("Close")
    );
    assert!(rt.find("research-copied").is_none());
    tap(&mut rt, "research-copy");
    let payload = rt.copy_request.take().expect("copy payload");
    assert_eq!(
        &*payload,
        "Question: What did we decide?\n\n\
         We chose the annual plan.\n\n\
         Sources:\n\
         - Confluence: Launch plan — https://example.com/launch\n\
         - Workspace: docs/plan.md"
    );
    assert!(rt.find("research-copied").is_some());
    assert!(
        rt.elements()
            .into_iter()
            .any(|element| element.text.as_deref() == Some("Copied")),
        "copied feedback appears next to the actions"
    );
}

#[test]
fn copied_feedback_expires_after_copied_feedback() {
    let _lab = LabGuard::enable();
    let (mut rt, _, _) = runtime(live_recording(), false, true, research_size());
    rt.update(|capsule, _| {
        capsule.research.set_card(Some(Card {
            save: crate::meeting::research::SaveState::Ready,
            question: Some("What did we decide?".into()),
            status: CardStatus::Complete {
                answer: "We chose the annual plan.".into(),
                model: None,
                sources: Vec::new(),
            },
        }));
    });
    frame_n(&mut rt, 8);
    tap(&mut rt, "research-copy");
    assert!(rt.find("research-copied").is_some());
    std::thread::sleep(COPIED_FEEDBACK + Duration::from_millis(20));
    frame_n(&mut rt, 2);
    assert!(rt.find("research-copied").is_none());
    assert!(!rt.state.research.copied());
}

#[test]
fn long_answers_and_sources_scroll_in_one_bounded_body_and_follow_newest_unless_scrolled() {
    let _lab = LabGuard::enable();
    let size = research_size();
    let long_answer = (0..30)
        .map(|index| format!("Line {index}: the answer keeps streaming with details."))
        .collect::<Vec<_>>()
        .join("\n");
    for corner in [
        MeetingIndicatorCorner::TopLeft,
        MeetingIndicatorCorner::TopRight,
        MeetingIndicatorCorner::BottomLeft,
        MeetingIndicatorCorner::BottomRight,
    ] {
        let (mut rt, _, _) = runtime(live_recording(), false, true, size);
        let answer = long_answer.clone();
        rt.update(move |capsule, _| {
            capsule.corner = corner;
            capsule.research.set_card(Some(Card {
                save: crate::meeting::research::SaveState::Ready,
                question: Some("What is the full plan?".into()),
                status: CardStatus::Complete {
                    answer: answer.clone(),
                    model: None,
                    sources: (0..6)
                        .map(|index| ResearchSource {
                            service: "Confluence".into(),
                            title: format!("Source page number {index}"),
                            link: Some(format!("https://example.com/source/{index}")),
                        })
                        .collect(),
                },
            }));
        });
        frame_n(&mut rt, 120);
        let card = element(&rt, "research-card").rect;
        let scroll = element(&rt, "research-answer-scroll").rect;
        assert!(
            scroll[3] <= RESEARCH_ANSWER_MAX_HEIGHT + 1.0,
            "{corner:?}: viewport {scroll:?}"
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
        assert!(
            card[3] - CARD_PAD * 2.0 > 0.0,
            "{corner:?}: card has room for its padded body"
        );
        let answer = element(&rt, "research-answer").rect;
        assert!(
            answer[0] >= card[0] + CARD_PAD - 0.5
                && answer[0] + answer[2] <= card[0] + card[2] - CARD_PAD + 0.5,
            "{corner:?}: answer outside card"
        );
        assert!(
            element(&rt, "research-sources").rect[0] >= card[0] + CARD_PAD - 0.5,
            "{corner:?}: sources outside card"
        );
    }

    // Streaming follows the newest text while pinned, and a user scroll detaches.
    let (mut rt, _, _) = runtime(live_recording(), false, true, size);
    rt.update(|capsule, _| {
        capsule
            .research
            .set_card(Some(working(Progress::WritingAnswer, &long_answer)));
    });
    frame_n(&mut rt, 60);
    assert_eq!(rt.scroll_pinned("research-answer-scroll"), Some(true));
    assert_eq!(rt.scroll_at_bottom("research-answer-scroll"), Some(true));
    rt.update(|capsule, _| {
        capsule.research.set_card(Some(working(
            Progress::WritingAnswer,
            &format!("{long_answer}\nNewest streamed line."),
        )));
    });
    frame_n(&mut rt, 30);
    assert_eq!(rt.scroll_pinned("research-answer-scroll"), Some(true));
    assert_eq!(rt.scroll_at_bottom("research-answer-scroll"), Some(true));

    let scroll = element(&rt, "research-answer-scroll").rect;
    let content = element(&rt, "research-answer").rect;
    assert!(
        scroll[3] > 0.0 && content[3] > scroll[3],
        "content overflows the bounded viewport: {content:?} in {scroll:?}"
    );
    let (scroll_x, scroll_y) = (scroll[0] + scroll[2] / 2.0, scroll[1] + scroll[3] / 2.0);
    rt.pointer_move(scroll_x, scroll_y);
    rt.frame(1.0 / 60.0);
    rt.wheel(scroll_x, scroll_y, 120.0);
    for _ in 0..60 {
        rt.frame(1.0 / 60.0);
    }
    assert_eq!(
        rt.scroll_pinned("research-answer-scroll"),
        Some(false),
        "scrolling up detaches from the newest content"
    );
    rt.update(|capsule, _| {
        capsule.research.set_card(Some(working(
            Progress::WritingAnswer,
            &format!("{long_answer}\nNewest streamed line.\nOne more chunk."),
        )));
    });
    for _ in 0..30 {
        rt.frame(1.0 / 60.0);
    }
    assert_eq!(
        rt.scroll_pinned("research-answer-scroll"),
        Some(false),
        "new chunks do not pull a reader who scrolled away back down"
    );
}

#[test]
fn progress_and_card_copy_have_every_language() {
    const LANGUAGES: [&str; 12] = [
        "pl", "zh", "zh-Hant", "ja", "de", "es", "uk", "pt", "fr", "ru", "hu", "tr",
    ];
    struct English;
    impl Drop for English {
        fn drop(&mut self) {
            crate::desktop::i18n::apply(Some("en"));
        }
    }
    const PROGRESS: [Progress; 7] = [
        Progress::Checking,
        Progress::ReadingWorkspace,
        Progress::SearchingWorkspace,
        Progress::SearchingWeb,
        Progress::ReadingWeb,
        Progress::WritingAnswer,
        Progress::Researching,
    ];
    crate::desktop::i18n::apply(Some("en"));
    let english: Vec<String> = PROGRESS
        .into_iter()
        .map(super::card::progress_copy)
        .collect();
    for language in LANGUAGES {
        let _english = English;
        crate::desktop::i18n::apply(Some(language));
        for (progress, source) in PROGRESS.into_iter().zip(&english) {
            let copy = super::card::progress_copy(progress);
            assert!(!copy.is_empty(), "{language} {progress:?}");
            if language != "en" {
                assert_ne!(copy, *source, "{language} {progress:?}");
            }
        }
        let sources = crate::desktop::i18n::tr("Sources");
        assert!(!sources.is_empty(), "{language}");
        assert!(
            language == "fr" || sources != "Sources",
            "{language} fell back to English for Sources"
        );
        let opened = crate::desktop::i18n::tr_fill("Open {} in browser", "Docs");
        assert!(opened.contains("Docs"), "{language}: {opened}");
        assert!(!opened.contains("{}"), "{language}: {opened}");
        assert_ne!(
            opened, "Open Docs in browser",
            "{language} fell back to English for the source link label"
        );
    }
    // The failure copy remains localized alongside the card.
    crate::desktop::i18n::apply(Some("en"));
    assert_eq!(
        super::card::failure_copy(Failure::NotRunning),
        "OpenCode isn't running. Open it, then trigger research again."
    );
}

#[test]
fn long_question_clamps_to_two_lines_and_keeps_its_full_accessible_label() {
    let _lab = LabGuard::enable();
    let question = "What did the /srv/projects/hex/docs/meeting-research-guide.md and https://example.com/docs/meeting-research say about the annual pricing plan, renewal dates, and billing team handoff?";
    let (mut rt, _, _) = runtime(live_recording(), false, true, research_size());
    rt.update(|capsule, _| {
        capsule.research.set_card(Some(Card {
            save: crate::meeting::research::SaveState::Ready,
            question: Some(question.into()),
            status: CardStatus::Working {
                progress: Default::default(),
                answer: String::new(),
            },
        }));
    });
    frame_n(&mut rt, 8);
    let elements = rt.elements();
    let label = elements
        .iter()
        .find(|element| element.key.as_deref() == Some("research-question"))
        .unwrap();
    assert_eq!(label.text.as_deref(), Some(question));
    assert!(
        label.truncate && label.text_cut,
        "Rune ellipsizes the question"
    );
    assert!(label.rect[3] <= 40.5, "two strong lines: {:?}", label.rect);
    let heading = elements
        .iter()
        .find(|element| element.key.as_deref() == Some("research-question-row"))
        .unwrap();
    assert_eq!(heading.accessible_name.as_deref(), Some(question));
    let status = elements
        .iter()
        .find(|element| element.key.as_deref() == Some("research-status"))
        .unwrap();
    assert_eq!(
        status.accessible_name.as_deref(),
        Some("Checking the meeting and workspace…")
    );
}
