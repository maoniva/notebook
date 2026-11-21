use host_contract::PointerButton;
use notebook_editing::{Edit, StepJoining, lift_list_item};
use notebook_model::{BlockId, Indent, Kind, Selection};

use super::applying::Applying;
use super::named::loaded_block;
use super::{
    Action, Ask, ContentChange, InterfaceModel, LoadedNotebook, ReadFirst, ToolbarShowing,
};
use crate::actions::NamedAction;
use crate::kinds::kind_edit;

impl InterfaceModel {
    pub(super) fn apply_gesture(
        &mut self,
        gesture: &Action,
        applying: &mut Applying<'_, impl LoadedNotebook>,
    ) -> Result<bool, ReadFirst> {
        Ok(match *gesture {
            Action::Press {
                selection, button, ..
            } => self.press(selection, button, applying),
            Action::ReleasePress => self.release_press(),
            Action::DragSelection(selection) => {
                self.set_selection(selection);
                true
            }
            Action::ToggleCheckedAt(item) => self.toggle_checked_at(item, applying)?,
            Action::LiftListItem(item) => {
                self.dragged_list_item = Some(item);
                true
            }
            Action::DropListItem { gap, indent } => self.drop_list_item(gap, indent, applying)?,
            Action::PutBackListItem => self.dragged_list_item.take().is_some(),
            _ => false,
        })
    }

    fn press(
        &mut self,
        selection: Selection,
        button: PointerButton,
        applying: &mut Applying<'_, impl LoadedNotebook>,
    ) -> bool {
        self.set_selection(selection);
        self.typing_format = None;
        if button == PointerButton::Secondary {
            self.toolbar = ToolbarShowing::Shown;
        } else if selection.is_caret() {
            self.toolbar = ToolbarShowing::Hidden;
        }
        applying.change(ContentChange::EndUndoStep);
        applying.ask(Ask::TellTextInput { text: false });
        true
    }

    fn release_press(&mut self) -> bool {
        let holds_characters = self
            .selection()
            .is_some_and(|selection| !selection.is_caret());
        if holds_characters {
            self.toolbar = ToolbarShowing::Shown;
        }
        holds_characters
    }

    fn toggle_checked_at(
        &mut self,
        item: BlockId,
        applying: &mut Applying<'_, impl LoadedNotebook>,
    ) -> Result<bool, ReadFirst> {
        let Some(note_block) = loaded_block(applying.run(), item)
            .filter(|note_block| matches!(note_block.block.kind(), Kind::Checkbox { .. }))
            .cloned()
        else {
            return Ok(false);
        };
        let edit = kind_edit(NamedAction::ToggleChecked, &[note_block]);
        self.make_alone_edit(edit, applying)?;
        Ok(true)
    }

    fn drop_list_item(
        &mut self,
        gap: usize,
        indent: Indent,
        applying: &mut Applying<'_, impl LoadedNotebook>,
    ) -> Result<bool, ReadFirst> {
        let Some(item) = self.dragged_list_item else {
            return Ok(false);
        };
        let edit = lift_list_item(applying.run(), item)
            .and_then(|lifted| lifted.landing_edit(gap, indent));
        let moved = self.make_alone_edit(edit, applying)?;
        self.dragged_list_item = None;
        Ok(moved)
    }

    fn make_alone_edit(
        &mut self,
        edit: Option<Edit>,
        applying: &mut Applying<'_, impl LoadedNotebook>,
    ) -> Result<bool, ReadFirst> {
        applying.change(ContentChange::EndUndoStep);
        let (Some(edit), Some(selection)) = (edit, self.selection()) else {
            return Ok(false);
        };
        let Some(after) = applying.edit_reading_notes(&edit, selection, StepJoining::Alone)? else {
            return Ok(false);
        };
        self.set_selection(after);
        applying.ask(Ask::TellTextInput { text: true });
        Ok(true)
    }
}
