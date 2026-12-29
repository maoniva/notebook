use host_contract::{ModifierKey, Modifiers};

/// What an item of the Edit menu does to the field of an open alert, in place of the app's text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldEditing {
    /// Cuts the selected text.
    Cut,
    /// Copies the selected text.
    Copy,
    /// Pastes over the selected text.
    Paste,
    /// Selects all the text.
    SelectAll,
    /// Undoes the last change.
    Undo,
    /// Makes the change undone last again.
    Redo,
}

impl FieldEditing {
    /// What the item of the menu bar with this key does to the field, or `None` for any other key.
    #[must_use]
    pub fn of_key(key_equivalent: &str, modifiers: Modifiers) -> Option<Self> {
        let command = Modifiers::NONE.with(ModifierKey::Command);
        if modifiers == command.with(ModifierKey::Shift) {
            return (key_equivalent.eq_ignore_ascii_case("z")).then_some(Self::Redo);
        }
        if modifiers != command {
            return None;
        }
        match key_equivalent {
            "x" => Some(Self::Cut),
            "c" => Some(Self::Copy),
            "v" => Some(Self::Paste),
            "a" => Some(Self::SelectAll),
            "z" => Some(Self::Undo),
            _ => None,
        }
    }
}
