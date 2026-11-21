use notebook_editing::{Edit, FragmentPut, LoadedRun, StepJoining, selection_in_order};
use notebook_model::{Formats, Fragment, NoteBlock, Selection, TextPosition};

use super::applying::Applying;
use super::named::loaded_block;
use super::{ContentChange, InterfaceModel, LoadedNotebook, ReadFirst, TextRange, ToolbarShowing};
use crate::typing::{TypedPiece, typed_pieces};

impl InterfaceModel {
    /// Types `text` over `over` for the platform's text input: over the whole composition it goes in as an undo step
    /// of its own, beside it in its block the composition stays open, and otherwise the composition ends first.
    pub(super) fn type_text(
        &mut self,
        over: TextRange,
        text: &str,
        applying: &mut Applying<'_, impl LoadedNotebook>,
    ) -> Result<bool, ReadFirst> {
        self.toolbar = ToolbarShowing::Hidden;
        if let Some(composition) = self.composition.clone() {
            if let Some(over) = composition.range_without_it(over, applying.run()) {
                let finishes_deletion = self
                    .let_go_of_composition()
                    .is_some_and(|composition| composition.finishes_deletion);
                applying.change(ContentChange::EndUndoStep);
                if self.replace_range(over, text, applying)? && finishes_deletion {
                    applying.change(ContentChange::JoinLatestUndoSteps);
                }
                applying.change(ContentChange::EndUndoStep);
                return Ok(true);
            }
            if self.type_beside_composition(over, text, &composition, applying)? {
                return Ok(true);
            }
            self.end_composition(applying)?;
        }
        self.replace_range(over, text, applying)?;
        Ok(true)
    }

    /// Replaces `range` with `text`, a line break splitting the block, and asks to reveal the selection head. A range
    /// that is exactly the line break between two blocks joins them. Gives back whether it changed the text.
    pub(super) fn replace_range(
        &mut self,
        range: TextRange,
        text: &str,
        applying: &mut Applying<'_, impl LoadedNotebook>,
    ) -> Result<bool, ReadFirst> {
        applying.read_beside_positions(&[range.start, range.end])?;
        let before = self.selection();
        self.select_from_to(range);
        let joined = is_one_line_break(applying.run(), range);
        if joined {
            let join = Edit::JoinBlock {
                block: range.end.block,
            };
            let after = match self.selection() {
                Some(selection) => {
                    applying.edit_reading_notes(&join, selection, StepJoining::Typing)?
                }
                None => None,
            };
            match after {
                Some(after) => self.set_selection(after),
                None => {
                    if let Some(before) = before {
                        self.set_selection(before);
                    }
                    return Ok(false);
                }
            }
        }
        let mut pieces = typed_pieces(text);
        if pieces.is_empty() {
            pieces.push(TypedPiece::Text(String::new()));
        }
        let typed = self.type_pieces(&pieces, applying)?;
        if let Some(selection) = self.selection() {
            applying.ask(super::Ask::Reveal(selection.head));
        }
        Ok(joined || typed)
    }

    fn type_pieces(
        &mut self,
        pieces: &[TypedPiece],
        applying: &mut Applying<'_, impl LoadedNotebook>,
    ) -> Result<bool, ReadFirst> {
        let mut edited = false;
        for piece in pieces {
            let Some(selection) = self.selection() else {
                break;
            };
            let typed = match piece {
                TypedPiece::Text(text) => self.type_over_selection(selection, text, applying)?,
                TypedPiece::LineBreak => {
                    if !selection.is_caret() {
                        self.type_over_selection(selection, "", applying)?;
                    }
                    self.split_at_caret(applying)?
                }
            };
            edited |= typed;
            if !typed {
                break;
            }
        }
        Ok(edited)
    }

    /// Replaces `selection` with `text` in the typing formats, as a typing edit, and moves the typing format along
    /// with the caret. Gives back whether it planned, or had nothing to do at a caret with no text.
    pub(super) fn type_over_selection(
        &mut self,
        selection: Selection,
        text: &str,
        applying: &mut Applying<'_, impl LoadedNotebook>,
    ) -> Result<bool, ReadFirst> {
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
            return Ok(true);
        }
        let Some(block) = loaded_block(run, start.block) else {
            return Ok(false);
        };
        let formats = self.typing_formats_at(selection, &block.block, start.text_offset);
        let edit = replacement(start, end, text, formats);
        let after = applying.edit_reading_notes(&edit, selection, StepJoining::Typing)?;
        if let Some(after) = after {
            self.set_selection(after);
        }
        self.keep_typing_format_at(selection);
        Ok(after.is_some())
    }

    /// Splits the block at the caret as a typing edit. Gives back whether it planned.
    pub(super) fn split_at_caret(
        &mut self,
        applying: &mut Applying<'_, impl LoadedNotebook>,
    ) -> Result<bool, ReadFirst> {
        let Some(selection) = self.selection() else {
            return Ok(false);
        };
        let Some(caret) = selection.caret_position() else {
            return Ok(false);
        };
        let new_block = applying.new_ids().new_block_id();
        let split = Edit::SplitBlock {
            at: caret,
            new_block,
        };
        let after = applying.edit_reading_notes(&split, selection, StepJoining::Typing)?;
        if let Some(after) = after {
            self.set_selection(after);
        }
        Ok(after.is_some())
    }

    /// Selects `range`, unless the selection is already the same range the other way round.
    pub(super) fn select_from_to(&mut self, range: TextRange) {
        let backward = Selection {
            anchor: range.end,
            head: range.start,
        };
        if self.selection() != Some(backward) {
            self.set_selection(Selection {
                anchor: range.start,
                head: range.end,
            });
        }
    }

    pub(super) fn put_fragment(
        &mut self,
        fragment: Fragment,
        applying: &mut Applying<'_, impl LoadedNotebook>,
    ) -> Result<bool, ReadFirst> {
        self.typing_format = None;
        let Some(selection) = self.selection() else {
            return Ok(true);
        };
        applying.read_beside(selection)?;
        let Ok((start, end)) = selection_in_order(applying.run(), selection) else {
            return Ok(true);
        };
        let new_blocks = (1..fragment.blocks().len())
            .map(|_| applying.new_ids().new_block_id())
            .collect();
        let edit = Edit::PutFragment(FragmentPut {
            start,
            end,
            fragment,
            new_blocks,
        });
        self.edit_alone_and_show(&edit, selection, applying)?;
        Ok(true)
    }

    pub(super) fn delete_cut(
        &mut self,
        cut: Selection,
        applying: &mut Applying<'_, impl LoadedNotebook>,
    ) -> Result<bool, ReadFirst> {
        if self.selection() != Some(cut) {
            return Ok(false);
        }
        let Ok((start, end)) = selection_in_order(applying.run(), cut) else {
            return Ok(true);
        };
        let edit = Edit::ReplaceAcross {
            start,
            end,
            text: String::new(),
            formats: Formats::NONE,
        };
        self.edit_alone_and_show(&edit, cut, applying)?;
        Ok(true)
    }

    fn edit_alone_and_show(
        &mut self,
        edit: &Edit,
        selection: Selection,
        applying: &mut Applying<'_, impl LoadedNotebook>,
    ) -> Result<(), ReadFirst> {
        if let Some(after) = applying.edit_reading_notes(edit, selection, StepJoining::Alone)? {
            self.set_selection(after);
            applying.show_selection(after, true);
        }
        Ok(())
    }
}

fn is_one_line_break(run: LoadedRun<'_>, range: TextRange) -> bool {
    let Some(start_place) = NoteBlock::place_in(run.blocks, range.start.block) else {
        return false;
    };
    let next_after_start = run
        .blocks
        .get(start_place + 1)
        .map(|note_block| note_block.block.id());
    let start_is_block_end =
        run.blocks[start_place].block.text().len() == range.start.text_offset.get();
    next_after_start == Some(range.end.block)
        && start_is_block_end
        && range.end.text_offset.get() == 0
}

pub(super) fn replacement(
    start: TextPosition,
    end: TextPosition,
    text: &str,
    formats: Formats,
) -> Edit {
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
