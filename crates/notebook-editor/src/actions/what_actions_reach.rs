use super::NamedAction;

impl NamedAction {
    /// Whether the action moves the caret or the selection to another place, as moving, extending, selecting all,
    /// splitting a block, deleting and making a new note do.
    #[must_use]
    pub const fn moves_caret(self) -> bool {
        matches!(
            self,
            Self::Move(_)
                | Self::Extend(_)
                | Self::MoveToNotebookEnd(_)
                | Self::MoveToNoteEnd(_)
                | Self::ExtendToNoteEnd(_)
                | Self::SelectAll
                | Self::SplitBlock
                | Self::Delete(_)
                | Self::NewNote
        )
    }

    /// Whether a key may name the action while another control than the notebook view has the keyboard's focus:
    /// making a note, the sidebars, the note order, the text size, the settings pane and the switches of spelling and
    /// capitals, which act wherever the focus is.
    #[must_use]
    pub const fn applies_wherever_the_focus_is(self) -> bool {
        matches!(
            self,
            Self::NewNote
                | Self::ToggleSidebar(_)
                | Self::ToggleRelativeDates
                | Self::SetNoteOrder(_)
                | Self::ShowRecentlyDeleted
                | Self::ShowNotes
                | Self::ChangeTextSize(_)
                | Self::StartSearch
                | Self::ToggleSettingsPane
                | Self::ToggleCheckSpelling
                | Self::ToggleCorrectSpelling
                | Self::ToggleCapitalizeSentences
        )
    }

    /// Whether a key or the menu bar may name the action while a control that is neither the notebook view nor a text
    /// field has the keyboard's focus, such as the note list: what acts wherever the focus is, and undo and redo, so
    /// that a note deleted from the note list comes back from where it was deleted.
    #[must_use]
    pub const fn applies_while_another_control_has_the_focus(self) -> bool {
        self.applies_wherever_the_focus_is() || matches!(self, Self::Undo | Self::Redo)
    }

    /// Whether a key names the action while the settings pane is open too, which keeps every other key: closing the
    /// pane, and the text size, which one of its rows shows.
    #[must_use]
    pub const fn applies_over_the_settings_pane(self) -> bool {
        matches!(self, Self::ToggleSettingsPane | Self::ChangeTextSize(_))
    }

    /// Whether the action may change a setting, as the text size and the switches of spelling and capitals do.
    #[must_use]
    pub const fn may_change_settings(self) -> bool {
        matches!(
            self,
            Self::ChangeTextSize(_)
                | Self::ToggleCheckSpelling
                | Self::ToggleCorrectSpelling
                | Self::ToggleCapitalizeSentences
        )
    }

    /// Whether the action edits, copies or selects in whatever has the keyboard's focus, the notebook view or a text
    /// field, as undo, redo, cutting, the copies, the pastes and selecting all do.
    #[must_use]
    pub const fn edits_what_has_the_focus(self) -> bool {
        matches!(
            self,
            Self::Undo
                | Self::Redo
                | Self::Cut
                | Self::Copy
                | Self::CopyAsMarkdown
                | Self::Paste
                | Self::PasteAndMatchStyle
                | Self::SelectAll
        )
    }

    /// Whether the action acts on the selection, so that the blocks the selection is in are read back first when they
    /// were let go of. Moving to the notebook's ends, new note, undo, redo, the text size, the sidebars, the settings
    /// pane, the switches of spelling and capitals, cancel and showing the edit menu do not.
    #[must_use]
    pub const fn acts_on_selection(self) -> bool {
        !matches!(
            self,
            Self::ShowEditMenu
                | Self::ToggleSidebar(_)
                | Self::ToggleRelativeDates
                | Self::SetNoteOrder(_)
                | Self::StartSearch
                | Self::ShowRecentlyDeleted
                | Self::ShowNotes
                | Self::ToggleSettingsPane
                | Self::ToggleCheckSpelling
                | Self::ToggleCorrectSpelling
                | Self::ToggleCapitalizeSentences
                | Self::MoveToNotebookEnd(_)
                | Self::NewNote
                | Self::Undo
                | Self::Redo
                | Self::ChangeTextSize(_)
                | Self::Cancel
        )
    }

    /// Whether applying the action leaves the typing format as it was: formatting, showing the edit menu, the actions
    /// of the sidebars, the settings pane and the switches of spelling and capitals, which do not touch the text, and
    /// the paste that takes the typing format once the clipboard answers.
    #[must_use]
    pub const fn keeps_typing_format(self) -> bool {
        matches!(
            self,
            Self::ToggleFormat(_)
                | Self::PasteAndMatchStyle
                | Self::ShowEditMenu
                | Self::ToggleSidebar(_)
                | Self::ToggleRelativeDates
                | Self::SetNoteOrder(_)
                | Self::StartSearch
                | Self::ShowRecentlyDeleted
                | Self::ShowNotes
                | Self::ToggleSettingsPane
                | Self::ToggleCheckSpelling
                | Self::ToggleCorrectSpelling
                | Self::ToggleCapitalizeSentences
        )
    }
}
