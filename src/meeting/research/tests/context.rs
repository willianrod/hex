use super::super::context::{self, CONTEXT_WINDOW_MS, FOCUS_WINDOW_MS, MAX_CONTEXT_CHARS};
use super::super::reply::{self, ParsedReply};
use super::super::*;
use super::support::*;

#[test]
fn phrase_matches_word_aligned_and_takes_trailing_words_as_question() {
    let trigger_in_text = |text, phrase| context::triggers_in_text(text, phrase).into_iter().next();
    assert_eq!(
        trigger_in_text(
            "Let me take a look, at the billing decision!",
            DEFAULT_PHRASE
        ),
        Some(Trigger {
            question: Some("at the billing decision!".into())
        })
    );
    assert_eq!(
        trigger_in_text("so let me take a look.", DEFAULT_PHRASE),
        Some(Trigger { question: None })
    );
    assert_eq!(
        trigger_in_text("Let me take a look", DEFAULT_PHRASE),
        Some(Trigger { question: None })
    );
    for (text, question) in [
        (
            "Let me take a look. What did we decide?",
            "What did we decide?",
        ),
        (
            "Let me take a look! At the billing decision",
            "At the billing decision",
        ),
        ("Let me take a look? Is that settled?", "Is that settled?"),
    ] {
        assert_eq!(
            trigger_in_text(text, DEFAULT_PHRASE),
            Some(Trigger {
                question: Some(question.into())
            }),
            "{text}"
        );
    }
    for text in [
        "let me take a looker at this",
        "let me take a",
        "let me look at this",
        "please take a look",
        "let me take a look-elsewhere",
        "",
    ] {
        assert_eq!(trigger_in_text(text, DEFAULT_PHRASE), None, "{text}");
    }
}

#[test]
fn prompt_carries_metadata_bounded_transcript_focus_and_language() {
    let old_start = 1_000;
    let old_end = old_start + 500;
    let newest = old_start + CONTEXT_WINDOW_MS + 120_000;
    let mut entries = vec![mic(old_start, old_end, "very old discussion")];
    entries.push(system(
        newest - 20_000,
        newest - 19_000,
        "earlier context line",
    ));
    entries.push(mic(newest - 5_000, newest - 4_000, "the newest focus line"));
    let prompt = build_prompt(&metadata(), &entries, Some("What about pricing?"));
    for expected in [
        "Title: Design sync",
        "App: Zoom",
        "Calendar event: Weekly design sync",
        "Attendees: Dana, River",
        "Question from the user: What about pricing?",
        "Answer in the same language as the meeting transcript (en).",
        "Use only read-only local file tools (including files outside the workspace) and read-only web tools",
        "Never send messages",
        "MCP tools and resources are excluded: do not use MCP tools or resources.",
        "Question: <the question you are answering>",
        "Sources:",
        "- <Service>: <Title> — <link>",
        "omit the list when you used no sources",
        "earlier context line",
        "[FOCUS]",
        "the newest focus line",
    ] {
        assert!(
            prompt.contains(expected),
            "missing {expected:?} in {prompt}"
        );
    }
    for absent in [
        "hex meetings search",
        "hex mcp",
        "connected tools",
        "very old discussion",
    ] {
        assert!(
            !prompt.contains(absent),
            "unexpected {absent:?} in {prompt}"
        );
    }
    assert!(
        prompt.contains("You: earlier context line")
            || prompt.contains("Them: earlier context line")
    );
    assert!(prompt.contains("You: the newest focus line"));

    // Without an explicit question, the agent is asked to infer it from focus.
    let inferred = build_prompt(&metadata(), &entries, None);
    assert!(inferred.contains("Identify the open question from the focus turns"));
    assert!(!inferred.contains("Question from the user:"));

    // The newest lines stay in place while the context stays within budget.
    let mut many = Vec::new();
    for index in 0..200u64 {
        many.push(mic(index * 1_000, index * 1_000 + 900, "filler words here"));
    }
    many.push(mic(200_000, 200_900, "latest important line"));
    let context = context::transcript_context(&many, &metadata());
    assert!(context.chars().count() <= MAX_CONTEXT_CHARS + 100);
    assert!(context.contains("latest important line"));
    assert!(context.lines().last().unwrap().contains("[FOCUS]"));

    let parsed = reply::parse_reply(
        "Question: What did we decide about pricing?\nWe chose the annual plan.",
    );
    assert_eq!(
        parsed.question.as_deref(),
        Some("What did we decide about pricing?")
    );
    assert_eq!(parsed.answer, "We chose the annual plan.");
    assert!(parsed.sources.is_empty());
    for raw in [
        "**Question:** What did we decide about pricing?\nWe chose the annual plan.",
        "**Question:** **What did we decide about pricing?**\nWe chose the annual plan.",
        "**Question**: \"What did we decide about pricing?\"\nWe chose the annual plan.",
        "### Question: What did we decide about pricing?\nWe chose the annual plan.",
        "> Question: What did we decide about pricing?\nWe chose the annual plan.",
    ] {
        assert_eq!(
            reply::parse_reply(raw),
            ParsedReply {
                question: Some("What did we decide about pricing?".to_owned()),
                answer: "We chose the annual plan.".to_owned(),
                sources: Vec::new(),
            },
            "{raw}"
        );
    }
    assert_eq!(
        reply::parse_reply("No header here."),
        ParsedReply {
            question: None,
            answer: "No header here.".to_owned(),
            sources: Vec::new(),
        }
    );
    assert_eq!(FOCUS_WINDOW_MS, 60_000);
}

#[test]
fn trailing_sources_parse_into_structured_entries_and_bad_text_stays_readable() {
    let parsed = reply::parse_reply(
        "Question: Where is the launch doc?\n\
         In Confluence.\n\n\
         Sources:\n\
         - Confluence: Launch plan — https://example.com/launch\n\
         - GitHub: Issue #12 — https://github.com/example/repo/issues/12\n\
         - Workspace: docs/launch.md\n\
         - [Design notes](https://example.com/notes)\n\
         - https://example.com/bare\n",
    );
    assert_eq!(parsed.question.as_deref(), Some("Where is the launch doc?"));
    assert_eq!(parsed.answer, "In Confluence.");
    assert_eq!(
        parsed.sources,
        vec![
            ResearchSource {
                service: "Confluence".into(),
                title: "Launch plan".into(),
                link: Some("https://example.com/launch".into()),
            },
            ResearchSource {
                service: "GitHub".into(),
                title: "Issue #12".into(),
                link: Some("https://github.com/example/repo/issues/12".into()),
            },
            ResearchSource {
                service: "Workspace".into(),
                title: "docs/launch.md".into(),
                link: None,
            },
            ResearchSource {
                service: "example.com".into(),
                title: "Design notes".into(),
                link: Some("https://example.com/notes".into()),
            },
            ResearchSource {
                service: "example.com".into(),
                title: "example.com".into(),
                link: Some("https://example.com/bare".into()),
            },
        ]
    );
    for raw in [
        "## Sources\n- **Confluence**: Launch plan — <https://example.com/launch>\n- [Docs](https://example.com/docs)",
        "**Sources:**\n* Confluence: Launch plan — https://example.com/launch\n1. Wiki: Roadmap",
    ] {
        let parsed = reply::parse_reply(raw);
        assert_eq!(parsed.sources.len(), 2, "{raw}");
        assert_eq!(parsed.sources[0].service, "Confluence", "{raw}");
        assert_eq!(parsed.sources[0].title, "Launch plan", "{raw}");
        assert_eq!(
            parsed.sources[0].link.as_deref(),
            Some("https://example.com/launch"),
            "{raw}"
        );
    }

    // Empty sources omit the section and heading.
    assert_eq!(
        reply::parse_reply("The answer.\n\nSources:\n\n"),
        ParsedReply {
            question: None,
            answer: "The answer.".to_owned(),
            sources: Vec::new(),
        }
    );
    // A malformed source line keeps the whole trailing section readable.
    let raw = "The answer.\n\nSources:\n- not a source line\n- Confluence: Launch plan";
    assert_eq!(
        reply::parse_reply(raw),
        ParsedReply {
            question: None,
            answer: raw.to_owned(),
            sources: Vec::new(),
        }
    );
    // A non-http link stays text instead of becoming clickable.
    let raw = "The answer.\n\nSources:\n- Local: secret — file:///tmp/secret";
    let parsed = reply::parse_reply(raw);
    assert_eq!(parsed.sources.len(), 1);
    assert_eq!(parsed.sources[0].title, "secret — file:///tmp/secret");
    assert_eq!(parsed.sources[0].link, None);
    // "Sources:" in the middle of an answer is not a trailing list.
    assert_eq!(
        reply::parse_reply("Sources: mentioned earlier.\nThen the answer."),
        ParsedReply {
            question: None,
            answer: "Sources: mentioned earlier.\nThen the answer.".to_owned(),
            sources: Vec::new(),
        }
    );
}
