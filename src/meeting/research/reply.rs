//! Parsing the agent's reply into the interpreted question, answer, and
//! trailing structured sources list. Unrecognized trailing source text stays
//! in the answer so nothing the agent wrote disappears from the card.

use super::card::ResearchSource;

/// The parsed parts of an agent reply.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct ParsedReply {
    pub question: Option<String>,
    pub answer: String,
    pub sources: Vec<ResearchSource>,
}

/// Parses the agent's reply into the interpreted question, answer, and any
/// trailing `Sources:` list. The agent starts with a `Question:` line;
/// replies without one keep their whole text as the answer.
pub(super) fn parse_reply(raw: &str) -> ParsedReply {
    let (question, body) = split_question(raw);
    let (answer, sources) = split_sources(&body);
    ParsedReply {
        question,
        answer,
        sources,
    }
}

fn split_question(raw: &str) -> (Option<String>, String) {
    let mut question = None;
    let mut answer_lines = Vec::new();
    let mut found_header = false;
    for line in raw.lines() {
        if !found_header {
            match question_header(line) {
                QuestionHeader::Named(parsed) => {
                    found_header = true;
                    question = Some(parsed);
                    continue;
                }
                QuestionHeader::Blank => {
                    found_header = true;
                    continue;
                }
                QuestionHeader::NotHeader => {}
            }
        }
        answer_lines.push(line);
    }
    (question, answer_lines.join("\n"))
}

/// Parses a `Question:` header line, tolerating markdown headings, quotes,
/// emphasis (`**Question:**`, `**Question**:`), and case differences.
fn question_header(line: &str) -> QuestionHeader {
    let trimmed = line.trim().trim_start_matches(|character: char| {
        matches!(character, '#' | '>' | '-' | '+' | '*' | '_') || character.is_whitespace()
    });
    if !trimmed
        .get(.."question".len())
        .is_some_and(|head| head.eq_ignore_ascii_case("question"))
    {
        return QuestionHeader::NotHeader;
    }
    let mut rest = trimmed["question".len()..].trim_start();
    rest = rest.trim_start_matches(['*', '_']).trim_start();
    let mut rest = match rest.strip_prefix(':') {
        Some(rest) => rest.trim(),
        None => return QuestionHeader::NotHeader,
    };
    loop {
        let next = rest
            .trim_start_matches(['*', '_'])
            .trim_start()
            .trim_end_matches(['*', '_'])
            .trim()
            .trim_matches(['"', '“', '”', '\'', '`'])
            .trim();
        if next == rest {
            break;
        }
        rest = next;
    }
    if rest.is_empty() {
        QuestionHeader::Blank
    } else {
        QuestionHeader::Named(rest.to_owned())
    }
}

enum QuestionHeader {
    NotHeader,
    Blank,
    Named(String),
}

/// Splits a trailing `Sources:` list off the answer. Only a heading whose
/// remaining lines are all list items is consumed; a malformed or prose
/// section stays in the answer so its text remains readable.
fn split_sources(body: &str) -> (String, Vec<ResearchSource>) {
    let lines: Vec<&str> = body.lines().collect();
    let keep_raw = || (body.trim().to_owned(), Vec::new());
    let Some(index) = lines.iter().rposition(|line| sources_heading(line)) else {
        return keep_raw();
    };
    let rest = &lines[index + 1..];
    let mut sources = Vec::new();
    for line in rest {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let Some(content) = bullet_content(trimmed) else {
            return keep_raw();
        };
        if content.trim().is_empty() {
            continue;
        }
        let Some(source) = parse_source(content) else {
            return keep_raw();
        };
        sources.push(source);
    }
    let answer = lines[..index].join("\n").trim().to_owned();
    (answer, sources)
}

/// Whether `line` is a `Sources:` heading, with optional markdown heading,
/// emphasis, quote, or case differences.
fn sources_heading(line: &str) -> bool {
    let mut text = line.trim().trim_start_matches(|character: char| {
        matches!(character, '#' | '>' | '*' | '_') || character.is_whitespace()
    });
    text = text.trim_end_matches(['*', '_']).trim();
    if let Some(without_colon) = text.strip_suffix(':') {
        text = without_colon.trim().trim_matches(['*', '_']).trim();
    }
    text.eq_ignore_ascii_case("sources")
}

fn bullet_content(line: &str) -> Option<&str> {
    let line = line.trim();
    let first = line.chars().next()?;
    match first {
        '-' | '*' | '+' | '•' => {
            let rest = &line[first.len_utf8()..];
            if rest.is_empty() {
                Some("")
            } else if rest.starts_with(char::is_whitespace) {
                Some(rest.trim_start())
            } else {
                None
            }
        }
        character if character.is_ascii_digit() => {
            let rest = line.trim_start_matches(|character: char| character.is_ascii_digit());
            let rest = rest.strip_prefix('.').or_else(|| rest.strip_prefix(')'))?;
            if rest.is_empty() {
                Some("")
            } else if rest.starts_with(char::is_whitespace) {
                Some(rest.trim_start())
            } else {
                None
            }
        }
        _ => None,
    }
}

fn parse_source(content: &str) -> Option<ResearchSource> {
    let (label, link) = strip_link(content);
    let label = label.trim();
    if label.is_empty() {
        let link = link?;
        let host = host_of(&link)?;
        return Some(ResearchSource {
            service: host.clone(),
            title: host,
            link: Some(link),
        });
    }
    let (service, title) = if let Some((service, title)) = split_service(label) {
        (service, title)
    } else if let Some((service, title)) = bracket_service(label) {
        (service, title)
    } else if let Some(link) = &link {
        (host_of(link).unwrap_or_default(), label.to_owned())
    } else {
        return None;
    };
    let service = clean_label(&service);
    let title = clean_label(&title);
    if title.is_empty() {
        return None;
    }
    Some(ResearchSource {
        service,
        title,
        link,
    })
}

fn clean_label(text: &str) -> String {
    text.trim()
        .trim_matches(|character: char| matches!(character, '*' | '_' | '`'))
        .trim()
        .to_owned()
}

fn split_service(label: &str) -> Option<(String, String)> {
    let (service, title) = label.split_once(':')?;
    let service = service.trim();
    let title = title.trim();
    (!service.is_empty() && !title.is_empty()).then(|| (service.to_owned(), title.to_owned()))
}

fn bracket_service(label: &str) -> Option<(String, String)> {
    let rest = label.strip_prefix('[')?;
    let (service, title) = rest.split_once(']')?;
    let service = service.trim();
    let title = title.trim();
    (!service.is_empty() && !title.is_empty()).then(|| (service.to_owned(), title.to_owned()))
}

/// Strips a markdown link or trailing bare http(s) URL from a source line.
fn strip_link(text: &str) -> (String, Option<String>) {
    let text = text.trim();
    if let Some(link_start) = text.rfind("](")
        && text.ends_with(')')
    {
        let url = text[link_start + 2..text.len() - 1].trim();
        if let Some(url) = valid_link(url) {
            let before = &text[..link_start];
            if let Some(label_start) = before.rfind('[') {
                let prefix = before[..label_start].trim_end();
                let label = before[label_start + 1..].trim();
                let joined = match (prefix.is_empty(), label.is_empty()) {
                    (true, _) => label.to_owned(),
                    (false, true) => prefix.to_owned(),
                    (false, false) => format!("{prefix} {label}"),
                };
                return (joined, Some(url));
            }
        }
    }
    if let Some((label, url)) = trailing_url(text) {
        return (label, Some(url));
    }
    (text.to_owned(), None)
}

fn trailing_url(text: &str) -> Option<(String, String)> {
    let start = text.rfind(char::is_whitespace).map_or(0, |index| {
        index + text[index..].chars().next().map_or(0, char::len_utf8)
    });
    let token = &text[start..];
    let token = token.strip_prefix('<').unwrap_or(token);
    let token = token.strip_suffix('>').unwrap_or(token);
    let token = token.trim_end_matches(['.', ',', ';']);
    let url = valid_link(token)?;
    let before = text[..start]
        .trim_end()
        .trim_end_matches(['—', '–', '-', ':', '(', ','])
        .trim_end();
    Some((before.to_owned(), url))
}

fn valid_link(candidate: &str) -> Option<String> {
    let candidate = candidate.trim();
    if candidate.is_empty() || candidate.chars().any(|character| character.is_whitespace()) {
        return None;
    }
    let parsed = url::Url::parse(candidate).ok()?;
    if !matches!(parsed.scheme(), "http" | "https") || parsed.host_str().is_none() {
        return None;
    }
    Some(candidate.to_owned())
}

fn host_of(link: &str) -> Option<String> {
    url::Url::parse(link)
        .ok()?
        .host_str()
        .map(str::to_owned)
        .filter(|host| !host.is_empty())
}
