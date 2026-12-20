use super::super::context::{self, CONTEXT_WINDOW_MS, FOCUS_WINDOW_MS, MAX_CONTEXT_CHARS};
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
        "Use only read-only local workspace tools and read-only web tools",
        "Never send messages",
        "MCP tools and resources are excluded: do not use MCP tools or resources.",
        "Question: <the question you are answering>",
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
        "Sources:",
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

    let (question, answer) = context::parse_reply(
        "Question: What did we decide about pricing?\nWe chose the annual plan.",
    );
    assert_eq!(
        question.as_deref(),
        Some("What did we decide about pricing?")
    );
    assert_eq!(answer, "We chose the annual plan.");
    for raw in [
        "**Question:** What did we decide about pricing?\nWe chose the annual plan.",
        "**Question:** **What did we decide about pricing?**\nWe chose the annual plan.",
        "**Question**: \"What did we decide about pricing?\"\nWe chose the annual plan.",
        "### Question: What did we decide about pricing?\nWe chose the annual plan.",
        "> Question: What did we decide about pricing?\nWe chose the annual plan.",
    ] {
        assert_eq!(
            context::parse_reply(raw),
            (
                Some("What did we decide about pricing?".to_owned()),
                "We chose the annual plan.".to_owned()
            ),
            "{raw}"
        );
    }
    assert_eq!(
        context::parse_reply("No header here."),
        (None, "No header here.".to_owned())
    );
    assert_eq!(FOCUS_WINDOW_MS, 60_000);
}
