use host_contract::{ClipboardContent, ClipboardRepresentation};
use notebook_editing::{
    Edit, FRAGMENT_FORMAT, LoadedRun, StepJoining, fragment_bytes, fragment_plain_text,
    lift_fragment,
};
use notebook_model::{BlockId, Formats, NoteBlock, Selection, TextPosition};

use super::applying::{Applying, Way};
use super::{
    Ask, ContentChange, InterfaceModel, LoadedNotebook, ReadFirst, StepPatch, ToolbarShowing,
    TypingFormat,
};
use crate::actions::{CaretMovement, NamedAction, NotebookEnd, TextSizeChange};
use crate::caret_movement::SelectionWithCaretGoal;
use crate::formatting::format_toggled;
use crate::kinds::{indent_edit, kind_edit, move_edit};
use crate::typing::deletion;

impl InterfaceModel {
    pub(super) fn apply_named(
        &mut self,
        action: NamedAction,
        applying: &mut Applying<'_, impl LoadedNotebook>,
    ) -> Result<bool, ReadFirst> {
        if action.acts_on_selection() && !self.selection_is_loaded(applying.run()) {
            applying.read(ReadFirst::Selection)?;
        }
        if !matches!(
            action,
            NamedAction::ToggleFormat(_) | NamedAction::ShowEditMenu
        ) {
            self.typing_format = None;
        }
        match action {
            NamedAction::Move(movement) => self.move_selection(movement, false, applying),
            NamedAction::Extend(movement) => self.move_selection(movement, true, applying),
            NamedAction::MoveToNotebookEnd(end) => self.move_to_notebook_end(end, applying),
            NamedAction::MoveToNoteEnd(end) => self.move_to_note_end(end, false, applying),
            NamedAction::ExtendToNoteEnd(end) => self.move_to_note_end(end, true, applying),
            NamedAction::SelectAll => self.select_note(applying),
            NamedAction::SplitBlock => self.split_block(applying),
            NamedAction::Delete(movement) => self.delete(movement, applying),
            NamedAction::Cut => Ok(self.copy(true, applying)),
            NamedAction::Copy => Ok(self.copy(false, applying)),
            NamedAction::Paste => Ok(self.ask_to_paste(applying)),
            NamedAction::Undo => self.step_through_undo(Way::Undo, applying),
            NamedAction::Redo => self.step_through_undo(Way::Redo, applying),
            NamedAction::ToggleFormat(format) => Ok(self.toggle_format(format, applying)),
            NamedAction::SetKind(_)
            | NamedAction::ToggleListKind(_)
            | NamedAction::ToggleChecked
            | NamedAction::Indent
            | NamedAction::Outdent
            | NamedAction::MoveBlocks(_) => self.change_blocks(action, applying),
            NamedAction::NewNote => self.new_note(applying),
            NamedAction::Cancel => Ok(self.hide_toolbar_on_cancel()),
            NamedAction::ChangeTextSize(change) => Ok(self.change_text_size(change)),
            NamedAction::ShowEditMenu => {
                self.toolbar = ToolbarShowing::Hidden;
                applying.ask(Ask::ShowEditMenu);
                Ok(true)
            }
        }
    }

    fn hide_toolbar_on_cancel(&mut self) -> bool {
        let shown = self.toolbar == ToolbarShowing::Shown;
        self.toolbar = ToolbarShowing::Hidden;
        shown
    }

    fn selection_is_loaded(&self, run: LoadedRun<'_>) -> bool {
        self.selection().is_none_or(|selection| {
            [selection.anchor.block, selection.head.block]
                .into_iter()
                .all(|block| NoteBlock::place_in(run.blocks, block).is_some())
        })
    }

    fn move_selection(
        &mut self,
        movement: CaretMovement,
        extend: bool,
        applying: &mut Applying<'_, impl LoadedNotebook>,
    ) -> Result<bool, ReadFirst> {
        let Some(selection) = self.selection else {
            return Ok(false);
        };
        applying.read_beside(selection.selection())?;
        let Some(moved) = selection.moved(&applying.caret_blocks(), movement, extend) else {
            return Ok(false);
        };
        self.selection = Some(moved);
        applying.show_selection(moved.selection(), false);
        Ok(true)
    }

    fn move_to_notebook_end(
        &mut self,
        end: NotebookEnd,
        applying: &mut Applying<'_, impl LoadedNotebook>,
    ) -> Result<bool, ReadFirst> {
        if applying.notes().is_empty() {
            return Ok(false);
        }
        applying.read(match end {
            NotebookEnd::Start => ReadFirst::NotebookStart,
            NotebookEnd::End => ReadFirst::NotebookEnd,
        })?;
        let blocks = applying.run().blocks;
        let caret = match end {
            NotebookEnd::Start => blocks
                .first()
                .map(|first| TextPosition::start_of(first.block.id())),
            NotebookEnd::End => blocks.last().map(|last| TextPosition::end_of(&last.block)),
        };
        let Some(caret) = caret else {
            return Ok(false);
        };
        self.set_selection(Selection::caret(caret));
        applying.ask(Ask::JumpToNotebookEnd(end));
        applying.ask(Ask::TellTextInput { text: false });
        Ok(true)
    }

    fn select_note(
        &mut self,
        applying: &mut Applying<'_, impl LoadedNotebook>,
    ) -> Result<bool, ReadFirst> {
        let Some(head) = self.selection().map(|selection| selection.head) else {
            return Ok(false);
        };
        let Some(note) = loaded_block(applying.run(), head.block).map(|note_block| note_block.note)
        else {
            return Ok(false);
        };
        applying.read(ReadFirst::WholeNote(note))?;
        let blocks = applying.run().blocks;
        let in_note = || blocks.iter().filter(|note_block| note_block.note == note);
        let (Some(first), Some(last)) = (in_note().next(), in_note().next_back()) else {
            return Ok(false);
        };
        self.set_selection(Selection {
            anchor: TextPosition::start_of(first.block.id()),
            head: TextPosition::end_of(&last.block),
        });
        applying.ask(Ask::TellTextInput { text: false });
        Ok(true)
    }

    fn split_block(
        &mut self,
        applying: &mut Applying<'_, impl LoadedNotebook>,
    ) -> Result<bool, ReadFirst> {
        let Some(selection) = self.selection() else {
            return Ok(false);
        };
        applying.read_beside(selection)?;
        let mut before_split = selection;
        if !selection.is_caret()
            && let Some(after) = self.replace_selection(selection, "", applying)
        {
            before_split = after;
            self.set_selection(after);
        }
        let Some(caret) = before_split.caret_position() else {
            return Ok(false);
        };
        let new_block = applying.new_ids().new_block_id();
        let split = Edit::SplitBlock {
            at: caret,
            new_block,
        };
        let Some(after) = applying.edit(&split, before_split, StepJoining::Typing) else {
            return Ok(false);
        };
        self.set_selection(after);
        applying.show_selection(after, true);
        Ok(true)
    }

    fn delete(
        &mut self,
        movement: CaretMovement,
        applying: &mut Applying<'_, impl LoadedNotebook>,
    ) -> Result<bool, ReadFirst> {
        let Some(selection) = self.selection() else {
            return Ok(false);
        };
        applying.read_beside(selection)?;
        let after = if selection.anchor.block == selection.head.block {
            let edit = loaded_block(applying.run(), selection.head.block).and_then(|note_block| {
                deletion(
                    &applying.caret_blocks(),
                    selection,
                    movement,
                    note_block.block.kind(),
                )
            });
            edit.and_then(|edit| applying.edit(&edit, selection, StepJoining::Typing))
        } else {
            self.replace_selection(selection, "", applying)
        };
        let Some(after) = after else {
            return Ok(false);
        };
        self.set_selection(after);
        applying.show_selection(after, true);
        Ok(true)
    }

    fn replace_selection(
        &self,
        selection: Selection,
        text: &str,
        applying: &mut Applying<'_, impl LoadedNotebook>,
    ) -> Option<Selection> {
        let run = applying.run();
        let place = |position: TextPosition| {
            NoteBlock::place_in(run.blocks, position.block)
                .map(|place| (place, position.text_offset))
        };
        let (start, end) = if place(selection.anchor) <= place(selection.head) {
            (selection.anchor, selection.head)
        } else {
            (selection.head, selection.anchor)
        };
        if selection.is_caret() && text.is_empty() {
            return Some(selection);
        }
        let block = &loaded_block(run, start.block)?.block;
        let formats = self.typing_formats_at(selection, block, start.text_offset);
        let edit = replacement(start, end, text, formats);
        applying.edit(&edit, selection, StepJoining::Typing)
    }

    fn copy(&self, cut: bool, applying: &mut Applying<'_, impl LoadedNotebook>) -> bool {
        let Some(selection) = self.selection() else {
            return false;
        };
        let Ok(fragment) = lift_fragment(applying.run(), selection) else {
            return false;
        };
        let content = ClipboardContent {
            representations: vec![
                ClipboardRepresentation {
                    format: FRAGMENT_FORMAT.to_owned(),
                    bytes: fragment_bytes(&fragment),
                },
                ClipboardRepresentation::plain_text(&fragment_plain_text(&fragment)),
            ],
        };
        applying.ask(Ask::WriteClipboard {
            content,
            cut: cut.then_some(selection),
        });
        true
    }

    fn ask_to_paste(&self, applying: &mut Applying<'_, impl LoadedNotebook>) -> bool {
        if self.selection.is_none() {
            return false;
        }
        applying.ask(Ask::ReadClipboard);
        true
    }

    fn step_through_undo(
        &mut self,
        way: Way,
        applying: &mut Applying<'_, impl LoadedNotebook>,
    ) -> Result<bool, ReadFirst> {
        let selection = match applying.step(way) {
            StepPatch::NoStep => return Ok(false),
            StepPatch::NotLoaded => {
                applying.read(match way {
                    Way::Undo => ReadFirst::UndoStep,
                    Way::Redo => ReadFirst::RedoStep,
                })?;
                return Ok(false);
            }
            StepPatch::Ready(patch) => patch.selection,
        };
        applying.change(match way {
            Way::Undo => ContentChange::Undo,
            Way::Redo => ContentChange::Redo,
        });
        self.set_selection(selection);
        applying.show_selection(selection, true);
        Ok(true)
    }

    fn toggle_format(
        &mut self,
        format: Formats,
        applying: &mut Applying<'_, impl LoadedNotebook>,
    ) -> bool {
        let Some(selection) = self.selection() else {
            return false;
        };
        if let Some(caret) = selection.caret_position() {
            let Some(block) = loaded_block(applying.run(), caret.block) else {
                return false;
            };
            let formats = self.typing_formats_at(selection, &block.block, caret.text_offset);
            let toggled = if formats.contains(format) {
                formats.without(format)
            } else {
                formats.with(format)
            };
            self.typing_format = Some(TypingFormat {
                caret: selection,
                formats: toggled,
            });
            return true;
        }
        let Some(after) = format_toggled(applying.run().blocks, selection, format)
            .and_then(|edit| applying.edit(&edit, selection, StepJoining::Alone))
        else {
            return false;
        };
        self.set_selection(after);
        applying.show_selection(after, true);
        true
    }

    fn change_blocks(
        &mut self,
        action: NamedAction,
        applying: &mut Applying<'_, impl LoadedNotebook>,
    ) -> Result<bool, ReadFirst> {
        let Some(selection) = self.selection() else {
            return Ok(false);
        };
        applying.read_beside(selection)?;
        let touched = blocks_touched_by(applying.run(), selection);
        let edit = kind_edit(action, &touched)
            .or_else(|| indent_edit(action, &touched))
            .or_else(|| move_edit(action, &touched));
        let Some(edit) = edit else {
            return Ok(true);
        };
        if let Some(after) = applying.edit_reading_notes(&edit, selection, StepJoining::Alone)? {
            self.set_selection(after);
            applying.show_selection(after, true);
        }
        Ok(true)
    }

    fn change_text_size(&mut self, change: TextSizeChange) -> bool {
        let text_size = self.text_size_steps.stepped(self.text_size, change);
        if text_size != self.text_size {
            self.text_size = text_size;
            self.selection = self
                .selection
                .map(|selection| SelectionWithCaretGoal::new(selection.selection()));
        }
        true
    }
}

pub(super) fn loaded_block(run: LoadedRun<'_>, block: BlockId) -> Option<&NoteBlock> {
    run.blocks
        .iter()
        .find(|note_block| note_block.block.id() == block)
}

fn blocks_touched_by(run: LoadedRun<'_>, selection: Selection) -> Vec<NoteBlock> {
    let place = |block: BlockId| NoteBlock::place_in(run.blocks, block);
    match (place(selection.anchor.block), place(selection.head.block)) {
        (Some(anchor), Some(head)) => run.blocks[anchor.min(head)..=anchor.max(head)].to_vec(),
        _ => Vec::new(),
    }
}

fn replacement(start: TextPosition, end: TextPosition, text: &str, formats: Formats) -> Edit {
    if start.block == end.block {
        Edit::ReplaceText {
            block: start.block,
            start: start.text_offset,
            end: end.text_offset,
            text: text.to_owned(),
            formats,
        }
    } else {
        Edit::ReplaceAcross {
            start,
            end,
            text: text.to_owned(),
            formats,
        }
    }
}
