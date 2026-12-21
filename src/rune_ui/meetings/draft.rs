//! Shared text-field draft state for the Meetings settings rows: the field's
//! edit buffer and whether it has been bound to a saved value or edit yet.

use rune::TextEdit;

#[derive(Default)]
pub(in crate::rune_ui) struct Draft {
    edit: TextEdit,
    initialized: bool,
}

impl Draft {
    /// A draft showing `text` before it is bound to a saved value or edited.
    pub(in crate::rune_ui) fn unbound(text: &str) -> Self {
        Self {
            edit: TextEdit::new(text.to_owned()),
            initialized: false,
        }
    }

    #[cfg(test)]
    pub(in crate::rune_ui) fn initialized(text: &str) -> Self {
        Self {
            edit: TextEdit::new(text.to_owned()),
            initialized: true,
        }
    }

    pub(in crate::rune_ui) fn sync(&mut self, text: &str) {
        self.edit = TextEdit::new(text.to_owned());
        self.initialized = true;
    }

    pub(in crate::rune_ui) fn replace(&mut self, text: &str) {
        self.edit.replace_text(text.to_owned());
        self.initialized = true;
    }

    pub(in crate::rune_ui) fn on_edit(&mut self) -> &mut TextEdit {
        self.initialized = true;
        &mut self.edit
    }

    pub(in crate::rune_ui) fn edit(&self) -> &TextEdit {
        &self.edit
    }

    pub(in crate::rune_ui) fn project<T>(
        &self,
        parse: impl FnOnce(&str) -> Option<T>,
    ) -> Option<T> {
        if !self.initialized {
            return None;
        }
        parse(&self.edit.text)
    }

    pub(in crate::rune_ui) fn dirty_if(&self, differs: impl FnOnce(&str) -> bool) -> bool {
        self.initialized && differs(&self.edit.text)
    }

    /// Resets the draft to `after` when it was never initialized or `follows`
    /// says its current text still matches the old saved value.
    pub(in crate::rune_ui) fn rebase(&mut self, follows: impl FnOnce(&str) -> bool, after: &str) {
        if !self.initialized || follows(&self.edit.text) {
            self.replace(after);
        }
    }
}
