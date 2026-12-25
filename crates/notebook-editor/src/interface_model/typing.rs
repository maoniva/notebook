use notebook_editing::{
    Edit, FragmentPut, LoadedRun, StepJoining, fragment_of_lines_in_formats, selection_in_order,
};
use notebook_model::{
    Block, Formats, Fragment, NoteBlock, Selection, SelectionEnd, TextPosition, TextSelection,
};

use super::TextInputChange;
use super::applying::Applying;
use super::undo_step_ends::{replaces_text_already_typed, typed_joining};
use super::{
    ContentChange, InterfaceModel, LoadedNotebook, Pasted, ReadFirst, TextRange, ToolbarShowing,
};
use crate::typing::{TypedPiece, formats_of_character_at, typed_pieces};

impl InterfaceModel {
    pub(super) fn keep_typing_format_at(&mut self, typed_at: TextSelection) {
        if let (Some(held), Some(selection)) = (self.typing_format.as_mut(), self.selection)
            && held.caret == typed_at
        {
            held.caret = selection.selection().text();
        }
    }

    fn let_go_of_typing_format_unless(&mut self, selection: TextSelection) {
        if self
            .typing_format
            .is_some_and(|held| held.caret != selection)
        {
            self.typing_format = None;
        }
    }

    pub(super) fn select_from_platform(&mut self, selection: TextSelection) -> bool {
        let kept_ends = self
            .selection()
            .filter(|kept| kept.is_caret() || !selection.is_caret());
        let selection = kept_ends.map_or_else(
            || Selection::of_text(selection),
            |kept| {
                let keep = |set: TextPosition, kept: SelectionEnd| {
                    if set.is_at(kept.text_position()) {
                        kept
                    } else {
                        SelectionEnd::Text(set)
                    }
                };
                Selection {
                    anchor: keep(selection.anchor, kept.anchor),
                    head: keep(selection.head, kept.head),
                }
            },
        );
        if self.selection() != Some(selection) && !self.keyboard_caret_float {
            self.toolbar = ToolbarShowing::Hidden;
        }
        self.let_go_of_typing_format_unless(selection.text());
        self.set_selection(selection);
        true
    }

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
                applying.finishing_deletion(finishes_deletion, |applying| {
                    self.replace_range(over, text, applying)
                })?;
                applying.change(ContentChange::EndUndoStep);
                return Ok(true);
            }
            if self.type_beside_composition(over, text, applying)? {
                return Ok(true);
            }
            self.end_composition(applying)?;
            self.replace_range(over, text, applying)?;
            return Ok(true);
        }
        if self.replace_range(over, text, applying)? {
            self.start_list_at_typed_marker(text, applying)?;
        }
        Ok(true)
    }

    pub(super) fn replace_range(
        &mut self,
        range: TextRange,
        text: &str,
        applying: &mut Applying<'_, impl LoadedNotebook>,
    ) -> Result<bool, ReadFirst> {
        applying.read_beside_text_positions(&[range.start, range.end])?;
        let before = self.text_selection();
        let joining = typed_joining(range, text, applying.run());
        let own_step =
            before.is_some_and(|before| replaces_text_already_typed(before, range, text));
        if own_step || text.contains(Block::LINE_BREAKS) {
            applying.start_undo_step_with_next_edit();
        }
        self.select_from_to(range);
        let edited = applying.undoing_first_edit_to(before, |applying| {
            self.type_over_range(range, text, joining, applying)
        })?;
        let Some(edited) = edited else {
            if let Some(before) = before {
                self.set_text_selection(before);
            }
            return Ok(false);
        };
        if own_step && edited {
            applying.change(ContentChange::EndUndoStep);
        }
        if let Some(selection) = self.text_selection() {
            applying.ask(super::Ask::Reveal(selection.head));
        }
        Ok(edited)
    }

    fn type_over_range(
        &mut self,
        range: TextRange,
        text: &str,
        joining: StepJoining,
        applying: &mut Applying<'_, impl LoadedNotebook>,
    ) -> Result<Option<bool>, ReadFirst> {
        let joined = is_one_line_break(applying.run(), range);
        if joined {
            let join = Edit::JoinBlock {
                block: range.end.block,
            };
            let after = match self.text_selection() {
                Some(selection) => applying.edit_reading_notes(&join, selection, joining)?,
                None => None,
            };
            let Some(after) = after else {
                return Ok(None);
            };
            self.set_text_selection(after);
        }
        let mut pieces = typed_pieces(text);
        if pieces.is_empty() {
            pieces.push(TypedPiece::Text(String::new()));
        }
        let typed = self.type_pieces(&pieces, joining, applying)?;
        Ok(Some(joined || typed))
    }

    fn type_pieces(
        &mut self,
        pieces: &[TypedPiece],
        joining: StepJoining,
        applying: &mut Applying<'_, impl LoadedNotebook>,
    ) -> Result<bool, ReadFirst> {
        let mut edited = false;
        for piece in pieces {
            let Some(selection) = self.text_selection() else {
                break;
            };
            let typed = match piece {
                TypedPiece::Text(text) => {
                    self.type_over_selection(selection, text, joining, applying)?
                }
                TypedPiece::LineBreak => {
                    if !selection.is_caret() {
                        self.type_over_selection(selection, "", joining, applying)?;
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

    pub(super) fn type_over_selection(
        &mut self,
        selection: TextSelection,
        text: &str,
        joining: StepJoining,
        applying: &mut Applying<'_, impl LoadedNotebook>,
    ) -> Result<bool, ReadFirst> {
        if selection.is_caret() && text.is_empty() {
            return Ok(true);
        }
        let run = applying.run();
        let Ok((start, end)) = selection_in_order(run, selection) else {
            return Ok(false);
        };
        let Some(block) = run.block(start.block) else {
            return Ok(false);
        };
        let formats = self.typing_formats_at(selection, &block.block, start.text_offset);
        let edit = replacement(start, end, text, formats);
        let after = applying.edit_reading_notes(&edit, selection, joining)?;
        if let Some(after) = after {
            self.set_text_selection(after);
        }
        self.keep_typing_format_at(selection);
        Ok(after.is_some())
    }

    pub(super) fn split_at_caret(
        &mut self,
        applying: &mut Applying<'_, impl LoadedNotebook>,
    ) -> Result<bool, ReadFirst> {
        let Some(selection) = self.text_selection() else {
            return Ok(false);
        };
        let Some(caret) = selection.caret_position() else {
            return Ok(false);
        };
        let new_block = applying.new_block_id();
        let split = Edit::SplitBlock {
            at: caret,
            new_block,
        };
        let after = applying.edit_reading_notes(&split, selection, StepJoining::Typing)?;
        if let Some(after) = after {
            self.set_text_selection(after);
        }
        Ok(after.is_some())
    }

    pub(super) fn select_from_to(&mut self, range: TextRange) {
        let backward = TextSelection {
            anchor: range.end,
            head: range.start,
        };
        if self.text_selection() != Some(backward) {
            self.set_text_selection(TextSelection {
                anchor: range.start,
                head: range.end,
            });
        }
    }

    pub(super) fn put_pasted(
        &mut self,
        pasted: Pasted,
        applying: &mut Applying<'_, impl LoadedNotebook>,
    ) -> Result<bool, ReadFirst> {
        match pasted {
            Pasted::Fragment(fragment) => self.put_fragment(fragment, applying),
            Pasted::Text(text) => self.put_text_in_the_style_at_the_caret(&text, applying),
        }
    }

    fn put_fragment(
        &mut self,
        fragment: Fragment,
        applying: &mut Applying<'_, impl LoadedNotebook>,
    ) -> Result<bool, ReadFirst> {
        self.typing_format = None;
        if holds_nothing(&fragment) {
            return Ok(true);
        }
        let Some(selection) = self.text_selection() else {
            return Ok(true);
        };
        applying.read_beside(selection)?;
        let Ok((start, end)) = selection_in_order(applying.run(), selection) else {
            return Ok(true);
        };
        let new_blocks = (1..fragment.blocks().len())
            .map(|_| applying.new_block_id())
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

    fn put_text_in_the_style_at_the_caret(
        &mut self,
        text: &str,
        applying: &mut Applying<'_, impl LoadedNotebook>,
    ) -> Result<bool, ReadFirst> {
        let Some(selection) = self.text_selection() else {
            return Ok(true);
        };
        applying.read_beside(selection)?;
        let formats = {
            let run = applying.run();
            let Ok((start, _)) = selection_in_order(run, selection) else {
                return Ok(true);
            };
            let Some(block) = run.block(start.block) else {
                return Ok(true);
            };
            self.typing_formats_at(selection, &block.block, start.text_offset)
        };
        fragment_of_lines_in_formats(text, formats)
            .map_or(Ok(true), |fragment| self.put_fragment(fragment, applying))
    }

    pub(super) fn make_replacement(
        &mut self,
        over: TextRange,
        text: &str,
        applying: &mut Applying<'_, impl LoadedNotebook>,
    ) -> Result<bool, ReadFirst> {
        let (Some(selection), Some(replaced)) = (
            self.text_selection(),
            applying.run().block(over.start.block),
        ) else {
            return Ok(false);
        };
        let formats = formats_of_character_at(&replaced.block, over.start.text_offset);
        let edit = replacement(over.start, over.end, text, formats);
        self.toolbar = ToolbarShowing::Hidden;
        self.typing_format = None;
        self.edit_alone_and_show(&edit, selection, applying)?;
        Ok(true)
    }

    pub(super) fn delete_cut(
        &mut self,
        cut: TextSelection,
        applying: &mut Applying<'_, impl LoadedNotebook>,
    ) -> Result<bool, ReadFirst> {
        if self.text_selection() != Some(cut) {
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
        selection: TextSelection,
        applying: &mut Applying<'_, impl LoadedNotebook>,
    ) -> Result<(), ReadFirst> {
        if let Some(after) = applying.edit_reading_notes(edit, selection, StepJoining::Alone)? {
            self.set_text_selection(after);
            applying.show_selection(after, TextInputChange::TextAndSelection);
        }
        Ok(())
    }
}

fn holds_nothing(fragment: &Fragment) -> bool {
    matches!(fragment.blocks(), [only] if only.text().is_empty())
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
