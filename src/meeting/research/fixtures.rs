//! Test-only builders for saved research records.

use super::{ResearchSource, SavedResearch};

pub(crate) fn source(service: &str, title: &str, link: Option<&str>) -> ResearchSource {
    ResearchSource {
        service: service.into(),
        title: title.into(),
        link: link.map(str::to_owned),
    }
}

pub(crate) fn saved(
    question: Option<&str>,
    answer: &str,
    created_at_ms: u64,
    sources: Vec<ResearchSource>,
    model: Option<&str>,
    session_id: &str,
) -> SavedResearch {
    SavedResearch {
        question: question.map(str::to_owned),
        answer: answer.into(),
        sources,
        created_at_ms,
        model: model.map(str::to_owned),
        session_id: session_id.into(),
    }
}
