//! Labs › Meeting research's trigger rows in Meetings › Settings: the saved
//! spoken phrase with its draft validation, and the global research shortcut
//! wherever the window records shortcuts.

use rune::{El, TextEdit, col, text};
use rune_kit::TextInput;

use super::super::Ui;
use super::super::controls::{CardRow, DESCRIPTION, Paint, SELECT_WIDTH, icon_row};
use super::super::icons;
use super::draft::Draft;
use crate::app_settings::AppSettings;
use crate::desktop::i18n::tr;
use crate::dictation::voice_prompt::phrase_problem;
use crate::meeting::research::DEFAULT_PHRASE;

/// A draft of the research trigger phrase: invalid or empty drafts stay in
/// the field with a reason and never replace the saved phrase.
pub(in crate::rune_ui) struct ResearchPhraseDraft(Draft);

impl Default for ResearchPhraseDraft {
    fn default() -> Self {
        Self(Draft::unbound(DEFAULT_PHRASE))
    }
}

impl ResearchPhraseDraft {
    fn sync(&mut self, saved: &str) {
        self.0.sync(saved);
    }

    fn rebase(&mut self, before: &str, after: &str) {
        self.0
            .rebase(|text| text.trim() == before && before != after, after);
    }

    fn project(&self) -> Option<String> {
        self.0.project(|text| {
            let draft = text.trim();
            phrase_problem(draft).is_none().then(|| draft.to_owned())
        })
    }

    fn dirty(&self, saved: &str) -> bool {
        self.0.dirty_if(|text| text.trim() != saved)
    }

    fn edit(&self) -> &TextEdit {
        self.0.edit()
    }

    #[cfg(test)]
    fn edit_mut(&mut self) -> &mut TextEdit {
        self.0.on_edit()
    }

    fn on_edit(&mut self) -> &mut TextEdit {
        self.0.on_edit()
    }
}

impl super::MeetingsPane {
    /// The Meetings pane with the saved settings' research and radar drafts.
    pub(in crate::rune_ui) fn new(settings: &AppSettings) -> Self {
        let mut pane = Self::default();
        pane.radar_terms.sync(&settings.labs.meeting_radar_terms);
        pane.research_phrase
            .sync(&settings.meetings.research_phrase);
        pane
    }

    /// Applies every Meetings draft that passes validation to `candidate`.
    pub(in crate::rune_ui) fn project(&self, candidate: &mut AppSettings) {
        if let Some(terms) = self.radar_terms.project() {
            candidate.labs.meeting_radar_terms = terms;
        }
        if let Some(phrase) = self.research_phrase.project() {
            candidate.meetings.research_phrase = phrase;
        }
    }

    /// Rebases drafts a committed save touched, keeping the field's focus and
    /// caret while typing.
    pub(in crate::rune_ui) fn rebase_drafts(&mut self, before: &AppSettings, after: &AppSettings) {
        self.radar_terms.rebase(
            &before.labs.meeting_radar_terms,
            &after.labs.meeting_radar_terms,
        );
        self.research_phrase.rebase(
            &before.meetings.research_phrase,
            &after.meetings.research_phrase,
        );
    }

    /// Follows settings another writer saved: a lab toggled elsewhere resyncs
    /// its field, while a saved text change leaves unsaved typing alone.
    pub(in crate::rune_ui) fn follow_saved(&mut self, before: &AppSettings, after: &AppSettings) {
        if !self.radar_terms.dirty(&before.labs.meeting_radar_terms)
            && after.labs.meeting_radar_terms != before.labs.meeting_radar_terms
        {
            self.radar_terms.sync(&after.labs.meeting_radar_terms);
        }
        if after.labs.meeting_research != before.labs.meeting_research {
            self.research_phrase.sync(&after.meetings.research_phrase);
        } else if !self.research_phrase.dirty(&before.meetings.research_phrase)
            && after.meetings.research_phrase != before.meetings.research_phrase
        {
            self.research_phrase.rebase(
                &before.meetings.research_phrase,
                &after.meetings.research_phrase,
            );
        }
    }

    /// Shows `text` in the phrase field, as a scene fixture with validation.
    pub(in crate::rune_ui) fn show_research_phrase_draft(&mut self, text: &str) {
        self.research_phrase.sync(text);
    }
}

/// The research rows in Meetings › Settings when the lab is on: spoken phrase
/// and, when the window records shortcuts, the global research shortcut.
pub(in crate::rune_ui) fn rows(ui: &Ui, p: Paint) -> Vec<CardRow> {
    let mut rows: Vec<CardRow> = vec![phrase_row(ui, p).into()];
    if ui.records_shortcuts() {
        rows.extend(super::super::general::shortcut_rows(
            ui,
            p,
            "meeting-research-shortcut",
            &icons::KEYBOARD,
            tr("Shortcut"),
            super::super::ShortcutTarget::MeetingResearch,
            Some(tr("Start research during a recording")),
        ));
    }
    rows
}

fn phrase_row(ui: &Ui, p: Paint) -> El {
    let draft = &ui.meetings.research_phrase;
    let problem = phrase_problem(draft.edit().text.trim());
    let mut input = TextInput::new(draft.edit())
        .label(tr("Research phrase"))
        .placeholder(DEFAULT_PHRASE)
        .width(Some(SELECT_WIDTH))
        .invalid(problem.is_some())
        .on_edit(|ui: &mut Ui| ui.meetings.research_phrase.on_edit());
    if let Some(problem) = problem {
        input = input.description(tr(problem.message()));
    }
    let field = input.build(p.k).key("meeting-research-phrase");
    let mut control = col().key("control").gap(4.0).child(field);
    if let Some(problem) = problem {
        control = control.child(
            text(tr(problem.message()))
                .key("meeting-research-phrase-error")
                .font(DESCRIPTION)
                .color(p.danger())
                .wrap(),
        );
    }
    icon_row(
        p,
        "meeting-research-phrase-row",
        &icons::MIC,
        tr("Research phrase"),
        Some(tr(
            "Say this on your microphone during a meeting to start research",
        )),
        control,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app_settings::AppSettings;
    use crate::rune_ui::offscreen;
    use crate::rune_ui::view;
    use crate::rune_ui::{Pane, SCENES, Service};
    use rune::Env;
    use rune::Runtime;
    use rune::text::TextSystem;

    fn runtime(mut ui: Ui) -> Runtime<Ui> {
        SCENES
            .iter()
            .find(|(name, _)| *name == "meetings-settings")
            .unwrap()
            .1(&mut ui);
        ui.pane = Pane::Meetings;
        ui.meetings.view = super::super::View::Settings;
        let text = TextSystem::new(rune_theme_opencode::FONTS, rune_theme_opencode::FAMILIES);
        let mut rt = offscreen::runtime(ui, view, (980.0, 1800.0), Env::new(true, 2.0), text);
        rt.settle_all();
        rt.frame(0.0);
        rt
    }

    fn settle(rt: &mut Runtime<Ui>) {
        for _ in 0..30 {
            rt.frame(1.0 / 30.0);
            rt.settle_all();
        }
        rt.frame(0.0);
    }

    #[cfg(any(target_os = "macos", target_os = "windows"))]
    fn tap(rt: &mut Runtime<Ui>, key: &str) {
        let (x, y) = rt.find(key).unwrap_or_else(|| panic!("missing {key}"));
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        settle(rt);
    }

    #[test]
    fn research_phrase_draft_validates_projects_and_rebases() {
        let saved = "let me take a look";
        let mut draft = ResearchPhraseDraft::default();
        draft.sync(saved);
        assert_eq!(draft.project(), Some(saved.to_owned()));
        *draft.edit_mut() = TextEdit::new("nope");
        assert!(draft.dirty(saved));
        assert_eq!(draft.project(), None);
        *draft.edit_mut() = TextEdit::new("  check the docs ");
        assert_eq!(draft.project(), Some("check the docs".into()));

        // External save while typing keeps the draft; once the field matches
        // the old saved text it adopts the new one.
        draft.rebase(saved, "say it clearer");
        assert_eq!(draft.edit().text, "  check the docs ");
        *draft.edit_mut() = TextEdit::new("say it clearer");
        draft.rebase("say it clearer", "let me take a look");
        assert_eq!(draft.edit().text, "let me take a look");
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn managed_policy_hides_the_research_rows() {
        use crate::policy::{Lock, Policy};
        let mut rt_state = runtime(Ui::with(
            AppSettings::default(),
            Service::Fixture(Vec::new()),
        ));
        rt_state.update(|ui, _| {
            ui.settings.labs.meeting_research = true;
            ui.settings.meetings.enabled = true;
        });
        let _locked = Policy::forced_for_test(Policy::default().with(Lock::OpenCodeProcessing));
        rt_state.invalidate();
        settle(&mut rt_state);
        assert!(
            rt_state.find("meeting-research-phrase-row").is_none(),
            "an OpenCode processing lock hides the research phrase"
        );
        assert!(
            rt_state.find("meeting-research-shortcut").is_none(),
            "an OpenCode processing lock hides the research shortcut"
        );
        drop(_locked);
        rt_state.invalidate();
        settle(&mut rt_state);
        assert!(rt_state.find("meeting-research-phrase-row").is_some());
    }

    #[test]
    fn meetings_research_rows_show_validate_phrase_and_start_recording() {
        let mut rt_state = runtime(Ui::with(
            AppSettings::default(),
            Service::Fixture(Vec::new()),
        ));
        assert!(rt_state.find("meeting-research-phrase").is_none());
        assert!(rt_state.find("meeting-research-shortcut").is_none());

        rt_state.update(|ui, _| {
            ui.settings.labs.meeting_research = true;
            ui.settings.meetings.enabled = true;
            ui.meetings
                .research_phrase
                .sync(&ui.settings.meetings.research_phrase);
        });
        settle(&mut rt_state);
        assert!(rt_state.find("meeting-research-phrase").is_some());
        assert_eq!(
            rt_state.state.meetings.research_phrase.edit().text,
            crate::meeting::research::DEFAULT_PHRASE
        );
        #[cfg(any(target_os = "macos", target_os = "windows"))]
        {
            assert!(rt_state.find("meeting-research-shortcut").is_some());
            assert!(rt_state.find("meeting-research-hotkey").is_some());
        }

        // Invalid draft stays in its field, reports why, and leaves the saved
        // phrase alone.
        rt_state.update(|ui, _| {
            *ui.meetings.research_phrase.edit_mut() = rune::TextEdit::new("nope");
        });
        rt_state.state.flush_drafts();
        settle(&mut rt_state);
        assert!(
            rt_state.state.settings.meetings.research_phrase
                == crate::meeting::research::DEFAULT_PHRASE
        );
        assert!(rt_state.find("meeting-research-phrase-error").is_some());

        // A valid draft saves and updates what the next trigger uses.
        rt_state.update(|ui, _| {
            *ui.meetings.research_phrase.edit_mut() = rune::TextEdit::new("check the docs");
        });
        rt_state.state.flush_drafts();
        settle(&mut rt_state);
        assert_eq!(
            rt_state.state.settings.meetings.research_phrase,
            "check the docs"
        );
        assert!(rt_state.find("meeting-research-phrase-error").is_none());

        // A phrase saved elsewhere follows into the field.
        let mut external = rt_state.state.settings.clone();
        external.meetings.research_phrase = "say it clearer".into();
        assert!(rt_state.state.adopt(external));
        settle(&mut rt_state);
        assert_eq!(
            rt_state.state.meetings.research_phrase.edit().text,
            "say it clearer"
        );

        // The recorder starts for the new shortcut target.
        #[cfg(any(target_os = "macos", target_os = "windows"))]
        {
            use crate::rune_ui::ShortcutTarget;
            tap(&mut rt_state, "meeting-research-hotkey");
            assert!(matches!(
                rt_state.state.capture,
                crate::rune_ui::settings::Capture::Listening {
                    target: ShortcutTarget::MeetingResearch,
                    ..
                }
            ));
        }

        // Turning the lab off hides the research rows.
        rt_state.state.settings.labs.meeting_research = false;
        rt_state.invalidate();
        settle(&mut rt_state);
        assert!(rt_state.find("meeting-research-phrase").is_none());
        assert!(rt_state.find("meeting-research-shortcut").is_none());
    }
}
