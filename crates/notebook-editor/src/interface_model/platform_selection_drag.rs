use super::{InterfaceModel, ToolbarShowing};

/// A finger's drag of the selection by a gesture of the platform's, from its start until it ends: whether the toolbar
/// showed as it started, and whether the platform wanted its edit menu during it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlatformSelectionDrag {
    toolbar_shown_at_start: bool,
    edit_menu_wanted: bool,
}

impl InterfaceModel {
    pub(super) fn apply_platform_gesture(&mut self, action: &super::Action) -> bool {
        match action {
            super::Action::EditMenuWanted { after_tap_in_place } => {
                self.edit_menu_wanted(*after_tap_in_place)
            }
            super::Action::StartPlatformSelectionDrag => self.start_platform_selection_drag(),
            super::Action::EndPlatformSelectionDrag => self.end_platform_selection_drag(),
            super::Action::StartKeyboardCaretFloat => self.float_caret_by_keyboard(true),
            super::Action::EndKeyboardCaretFloat => self.float_caret_by_keyboard(false),
            _ => false,
        }
    }

    pub(super) const fn start_platform_selection_drag(&mut self) -> bool {
        self.platform_selection_drag = Some(PlatformSelectionDrag {
            toolbar_shown_at_start: matches!(self.toolbar, ToolbarShowing::Shown),
            edit_menu_wanted: false,
        });
        self.toolbar = ToolbarShowing::Hidden;
        true
    }

    pub(super) fn end_platform_selection_drag(&mut self) -> bool {
        let Some(drag) = self.platform_selection_drag.take() else {
            return false;
        };
        let holds_characters = self
            .selection()
            .is_some_and(|selection| !selection.is_caret());
        let wants_toolbar =
            (drag.toolbar_shown_at_start && holds_characters) || drag.edit_menu_wanted;
        if wants_toolbar && !self.selection_ended() {
            self.toolbar = ToolbarShowing::Shown;
        }
        true
    }

    pub(super) const fn note_edit_menu_wanted_during_drag(&mut self) -> bool {
        let Some(drag) = self.platform_selection_drag.as_mut() else {
            return false;
        };
        drag.edit_menu_wanted = true;
        true
    }

    fn edit_menu_wanted(&mut self, after_tap_in_place: bool) -> bool {
        if self.selection_ended() {
            return false;
        }
        if self.note_edit_menu_wanted_during_drag() {
            return true;
        }
        let caret_tapped_in_place = after_tap_in_place
            && self
                .selection
                .is_some_and(|selection| selection.selection().is_caret());
        self.toolbar = if caret_tapped_in_place && self.toolbar == ToolbarShowing::Shown {
            ToolbarShowing::Hidden
        } else {
            ToolbarShowing::Shown
        };
        true
    }

    /// Whether a selection owns a finger's drag: the platform's selection drag, the keyboard's caret float or a
    /// dragged list item, so that the drag moves nothing else.
    #[must_use]
    pub const fn selection_owns_the_drag(&self) -> bool {
        self.platform_selection_drag.is_some()
            || self.keyboard_caret_float
            || self.dragged_list_item.is_some()
    }

    /// Whether the keyboard floats the caret, from the start of its float to its end.
    #[must_use]
    pub const fn keyboard_floats_caret(&self) -> bool {
        self.keyboard_caret_float
    }

    pub(super) const fn float_caret_by_keyboard(&mut self, floats: bool) -> bool {
        self.keyboard_caret_float = floats;
        true
    }
}
