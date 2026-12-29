use host_contract::PointerButton;

use super::Action;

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
            | Self::GoFromNoteTakenOut(_)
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
            | Self::GoFromNoteTakenOut(_)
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
