//! Shared text-field draft state for the Meetings settings rows: the field's
//! edit buffer and whether it follows the saved setting rather than an
//! unsaved edit.

use rune::TextEdit;

#[derive(Default)]
pub(in crate::rune_ui) struct Draft {
    pub(in crate::rune_ui) edit: TextEdit,
    pub(in crate::rune_ui) synced: bool,
}

impl Draft {
    #[cfg(test)]
    pub(in crate::rune_ui) fn synced(text: &str) -> Self {
        Self {
            edit: TextEdit::new(text.to_owned()),
            synced: true,
        }
    }

    pub(in crate::rune_ui) fn sync(&mut self, text: &str) {
        self.edit = TextEdit::new(text.to_owned());
        self.synced = true;
    }

    pub(in crate::rune_ui) fn replace(&mut self, text: &str) {
        self.edit.replace_text(text.to_owned());
        self.synced = true;
    }

    pub(in crate::rune_ui) fn on_edit(&mut self) -> &mut TextEdit {
        self.synced = true;
        &mut self.edit
    }

    pub(in crate::rune_ui) fn project<T>(
        &self,
        parse: impl FnOnce(&str) -> Option<T>,
    ) -> Option<T> {
        self.synced.then(|| parse(&self.edit.text)).flatten()
    }

    pub(in crate::rune_ui) fn dirty_if(&self, differs: impl FnOnce(&str) -> bool) -> bool {
        self.synced && differs(&self.edit.text)
    }
}
