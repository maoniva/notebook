use host_contract::PointerButton;

use super::Action;
use super::replacements::CaretAfterReplacements;
use crate::NamedAction;

impl Action {
    /// Whether the action may give a change to the settings, before which the app notes the place in the notebook
    /// view to keep should the text size change.
    #[must_use]
    pub const fn may_change_settings(&self) -> bool {
        match self {
            Self::Named(action) | Self::NamedByKey(action) => action.may_change_settings(),
            Self::SetSetting { .. } | Self::ResetAppearance => true,
            _ => false,
        }
    }

    /// Whether the person acts at the selection head with the action, by placing, moving or extending the selection or
    /// by changing its text, so that the note the head is in afterwards is one they went to. A move or a correction the
    /// app makes by an action of its own, such as the caret's at launch, is none, and neither is an action that names
    /// its note itself, as [`Action::GoToNote`] does.
    #[must_use]
    pub const fn is_made_at_selection_head(&self) -> bool {
        match self {
            Self::Press { .. }
            | Self::SelectMisspelledWord(_)
            | Self::ReleasePress
            | Self::DragSelection(_)
            | Self::SelectFromPlatform(_)
            | Self::EditMenuWanted {
                after_tap_in_place: true,
            }
            | Self::Type { .. }
            | Self::Compose { .. }
            | Self::MakeReplacements {
                caret: CaretAfterReplacements::AfterNewText,
                ..
            }
            | Self::PasteArrived(_)
            | Self::CutWritten(_) => true,
            Self::Named(named) | Self::NamedByKey(named) => named.is_made_at_selection_head(),
            Self::MakeReplacements {
                caret: CaretAfterReplacements::KeptInText,
                ..
            }
            | Self::EditMenuWanted {
                after_tap_in_place: false,
            }
            | Self::PlaceCaretAtLaunch(_)
            | Self::FocusWindow(_)
            | Self::ShowToolbar
            | Self::HideToolbar
            | Self::MoveNoteDateEnds(_)
            | Self::ToggleCheckedAt(_)
            | Self::LiftListItem(_)
            | Self::DropListItem { .. }
            | Self::PutBackListItem
            | Self::EndComposing
            | Self::FinishComposing
            | Self::StartPlatformSelectionDrag
            | Self::EndPlatformSelectionDrag
            | Self::StartKeyboardCaretFloat
            | Self::EndKeyboardCaretFloat
            | Self::EndSelection
            | Self::ShowChrome
            | Self::RestChrome
            | Self::KeepSidebarInFull(_)
            | Self::GoToNote(_)
            | Self::SwitchNotebook(_)
            | Self::FocusNotebookView(_)
            | Self::SettleSidebars(_)
            | Self::Search(_)
            | Self::LeaveSearch
            | Self::OpenSearchHit(_)
            | Self::SetWrittenDay { .. }
            | Self::CloseSettingsPane
            | Self::EditCustomNoteDateFormat(_)
            | Self::SetSetting { .. }
            | Self::ResetAppearance => false,
        }
    }

    /// Whether the action comes from the platform's text input or from the clipboard's reply, after which the caret's
    /// blink restarts when the selection moved, the platform set it or the action reveals a text position, and a
    /// frame is asked for when the model changed or the action made or asked anything.
    #[must_use]
    pub const fn comes_from_text_input(&self) -> bool {
        match self {
            Self::SelectFromPlatform(_)
            | Self::Type { .. }
            | Self::Compose { .. }
            | Self::EndComposing
            | Self::EndSelection
            | Self::FinishComposing
            | Self::PasteArrived(_)
            | Self::CutWritten(_)
            | Self::MakeReplacements {
                known_to_text_input: true,
                ..
            } => true,
            Self::Named(_)
            | Self::NamedByKey(_)
            | Self::PlaceCaretAtLaunch(_)
            | Self::FocusWindow(_)
            | Self::ShowToolbar
            | Self::HideToolbar
            | Self::Press { .. }
            | Self::SelectMisspelledWord(_)
            | Self::MakeReplacements { .. }
            | Self::ReleasePress
            | Self::DragSelection(_)
            | Self::MoveNoteDateEnds(_)
            | Self::ToggleCheckedAt(_)
            | Self::LiftListItem(_)
            | Self::DropListItem { .. }
            | Self::PutBackListItem
            | Self::EditMenuWanted { .. }
            | Self::StartPlatformSelectionDrag
            | Self::EndPlatformSelectionDrag
            | Self::StartKeyboardCaretFloat
            | Self::EndKeyboardCaretFloat
            | Self::ShowChrome
            | Self::RestChrome
            | Self::KeepSidebarInFull(_)
            | Self::GoToNote(_)
            | Self::SwitchNotebook(_)
            | Self::FocusNotebookView(_)
            | Self::SettleSidebars(_)
            | Self::Search(_)
            | Self::LeaveSearch
            | Self::OpenSearchHit(_)
            | Self::SetWrittenDay { .. }
            | Self::CloseSettingsPane
            | Self::EditCustomNoteDateFormat(_)
            | Self::SetSetting { .. }
            | Self::ResetAppearance => false,
        }
    }

    /// Whether the action shows the toolbar by a rule of its own, so that a toolbar that shows afterwards is followed
    /// as newly shown even when it showed before: showing it, a secondary press, the release of a press over
    /// characters and the moment the platform would show its edit menu.
    #[must_use]
    pub const fn shows_toolbar(&self) -> bool {
        match self {
            Self::ShowToolbar
            | Self::Press {
                button: PointerButton::Secondary,
                ..
            }
            | Self::ReleasePress
            | Self::EditMenuWanted { .. }
            | Self::EndPlatformSelectionDrag => true,
            Self::Press { .. }
            | Self::SelectMisspelledWord(_)
            | Self::MakeReplacements { .. }
            | Self::Named(_)
            | Self::NamedByKey(_)
            | Self::PlaceCaretAtLaunch(_)
            | Self::FocusWindow(_)
            | Self::HideToolbar
            | Self::StartPlatformSelectionDrag
            | Self::StartKeyboardCaretFloat
            | Self::EndKeyboardCaretFloat
            | Self::ShowChrome
            | Self::RestChrome
            | Self::KeepSidebarInFull(_)
            | Self::DragSelection(_)
            | Self::MoveNoteDateEnds(_)
            | Self::ToggleCheckedAt(_)
            | Self::LiftListItem(_)
            | Self::DropListItem { .. }
            | Self::PutBackListItem
            | Self::SelectFromPlatform(_)
            | Self::Type { .. }
            | Self::Compose { .. }
            | Self::EndComposing
            | Self::EndSelection
            | Self::FinishComposing
            | Self::PasteArrived(_)
            | Self::CutWritten(_)
            | Self::GoToNote(_)
            | Self::SwitchNotebook(_)
            | Self::FocusNotebookView(_)
            | Self::SettleSidebars(_)
            | Self::Search(_)
            | Self::LeaveSearch
            | Self::OpenSearchHit(_)
            | Self::SetWrittenDay { .. }
            | Self::CloseSettingsPane
            | Self::EditCustomNoteDateFormat(_)
            | Self::SetSetting { .. }
            | Self::ResetAppearance => false,
        }
    }
}

impl NamedAction {
    const fn is_made_at_selection_head(self) -> bool {
        match self {
            Self::Move(_)
            | Self::Extend(_)
            | Self::MoveToNotebookEnd(_)
            | Self::MoveToNoteEnd(_)
            | Self::ExtendToNoteEnd(_)
            | Self::SelectAll
            | Self::SplitBlock
            | Self::Delete(_)
            | Self::Cut
            | Self::Paste
            | Self::PasteAndMatchStyle
            | Self::Undo
            | Self::Redo
            | Self::ToggleFormat(_)
            | Self::SetKind(_)
            | Self::ToggleListKind(_)
            | Self::ToggleChecked
            | Self::Indent
            | Self::Outdent
            | Self::MoveBlocks(_)
            | Self::NewNote => true,
            Self::Copy
            | Self::CopyAsMarkdown
            | Self::Cancel
            | Self::ChangeTextSize(_)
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
            | Self::ToggleCapitalizeSentences => false,
        }
    }
}
