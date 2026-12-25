use host_contract::PointerButton;
use notebook_editing::{Edit, StepJoining, lift_list_item};
use notebook_model::{BlockId, Indent, Kind, Selection, TextSelection};

use super::TextInputChange;
use super::applying::Applying;
use super::{Ask, ContentChange, InterfaceModel, LoadedNotebook, ReadFirst, ToolbarShowing};
use crate::actions::NamedAction;
use crate::kinds::kind_edit;

impl InterfaceModel {
    pub(super) fn drag_selection(&mut self, selection: Selection) -> bool {
        self.set_selection(selection);
        if selection.holds_a_note_date_alone() {
            self.toolbar = ToolbarShowing::Hidden;
        }
        true
    }

    pub(super) const fn lift_list_item(&mut self, item: BlockId) -> bool {
        self.dragged_list_item = Some(item);
        true
    }

    pub(super) fn press(
        &mut self,
        selection: Selection,
        button: PointerButton,
        applying: &mut Applying<'_, impl LoadedNotebook>,
    ) -> bool {
        if button == PointerButton::Secondary {
            self.toolbar = ToolbarShowing::Shown;
        } else if selection.text().is_caret() {
            self.toolbar = ToolbarShowing::Hidden;
        }
        self.select_by_press(selection, applying);
        true
    }

    fn select_by_press(
        &mut self,
        selection: Selection,
        applying: &mut Applying<'_, impl LoadedNotebook>,
    ) {
        self.set_selection(selection);
        self.typing_format = None;
        applying.change(ContentChange::EndUndoStep);
        applying.ask(Ask::TellTextInput(TextInputChange::Selection));
    }

    pub(super) fn select_misspelled_word(
        &mut self,
        word: TextSelection,
        applying: &mut Applying<'_, impl LoadedNotebook>,
    ) -> bool {
        self.toolbar = ToolbarShowing::Hidden;
        self.select_by_press(Selection::of_text(word), applying);
        true
    }

    pub(super) fn release_press(&mut self) -> bool {
        let holds_characters = self
            .text_selection()
            .is_some_and(|selection| !selection.is_caret());
        if holds_characters {
            self.toolbar = ToolbarShowing::Shown;
        }
        holds_characters
    }

    pub(super) fn toggle_checked_at(
        &mut self,
        item: BlockId,
        applying: &mut Applying<'_, impl LoadedNotebook>,
    ) -> Result<bool, ReadFirst> {
        let Some(note_block) = applying
            .run()
            .block(item)
            .filter(|note_block| matches!(note_block.block.kind(), Kind::Checkbox { .. }))
            .cloned()
        else {
            return Ok(false);
        };
        let edit = kind_edit(NamedAction::ToggleChecked, &[note_block]);
        self.make_alone_edit(edit, applying)?;
        Ok(true)
    }

    pub(super) fn drop_list_item(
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
        let (Some(edit), Some(selection)) = (edit, self.text_selection()) else {
            return Ok(false);
        };
        let Some(after) = applying.edit_reading_notes(&edit, selection, StepJoining::Alone)? else {
            return Ok(false);
        };
        self.set_selection_after_edit(after, applying);
        applying.ask(Ask::TellTextInput(TextInputChange::TextAndSelection));
        Ok(true)
    }
}
