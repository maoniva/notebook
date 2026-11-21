use std::ops::Range;

use host_contract::{ComposingClause, InputRange};
use notebook_editing::{Edit, LoadedRun, StepJoining, block_with_text_replaced};
use notebook_model::{Block, BlockId, Formats, NoteBlock, Selection, TextOffset, TextPosition};

use super::applying::Applying;
use super::named::loaded_block;
use super::{
    Ask, ContentChange, InterfaceModel, LoadedNotebook, ReadFirst, TextRange, ToolbarShowing,
};

/// An input method's composing text: shown in a block as if it were typed there, and not in the block until the
/// composition ends.
///
/// It replaces `replaced` of the block's text. The library holds the block without it until the composition ends,
/// when one edit puts it in, so a composition is one edit and one undo step however many times the input method
/// changes it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Composition {
    block: BlockId,
    replaced: Range<usize>,
    text: String,
    clauses: Vec<ComposingClause>,
    selection_before: Option<Selection>,
    formats: Formats,
    pub(super) finishes_deletion: bool,
}

/// The composing text a [`super::Action::Compose`] carries.
pub struct ComposingText {
    pub text: String,
    pub selection_in_text: InputRange,
    pub clauses: Vec<ComposingClause>,
}

impl Composition {
    /// The block the composing text is in.
    #[must_use]
    pub const fn block(&self) -> BlockId {
        self.block
    }

    /// Where the composing text is in the block as it is shown.
    #[must_use]
    pub const fn in_shown_block(&self) -> Range<usize> {
        self.replaced.start..self.replaced.start + self.text.len()
    }

    /// The clauses of the composing text, relative to its start.
    #[must_use]
    pub fn clauses(&self) -> &[ComposingClause] {
        &self.clauses
    }

    /// `block`, the composing block as the library holds it, as it is shown: with the composing text in place of the
    /// text it replaces.
    #[must_use]
    pub fn shown_block(&self, block: &Block) -> Block {
        block_with_text_replaced(block, self.replaced.clone(), &self.text, self.formats)
            .unwrap_or_else(|_| block.clone())
    }

    fn growth(&self) -> isize {
        isize::try_from(self.text.len()).unwrap_or(isize::MAX)
            - isize::try_from(self.replaced.len()).unwrap_or(isize::MAX)
    }

    /// `position`, named in the block as it is shown, in the block as the library holds it, when it lies outside the
    /// composing text.
    fn in_stored_block(&self, position: TextPosition, run: LoadedRun<'_>) -> TextPosition {
        if position.block != self.block || position.text_offset.get() < self.in_shown_block().end
        {
            return position;
        }
        let byte = position
            .text_offset
            .get()
            .saturating_add_signed(-self.growth());
        loaded_block(run, self.block)
            .and_then(|stored| TextOffset::new(stored.block.text(), byte).ok())
            .map_or(position, |text_offset| TextPosition {
                block: self.block,
                text_offset,
            })
    }

    /// `over` in the blocks as the library holds them, when it covers the whole composing text.
    pub(super) fn range_without_it(&self, over: TextRange, run: LoadedRun<'_>) -> Option<TextRange> {
        let place = |position: TextPosition| {
            NoteBlock::place_in(run.blocks, position.block).map(|place| (place, position.text_offset.get()))
        };
        let composing = self.in_shown_block();
        let block_place = NoteBlock::place_in(run.blocks, self.block)?;
        let covers = place(over.start)? <= (block_place, composing.start)
            && (block_place, composing.end) <= place(over.end)?;
        covers.then(|| TextRange {
            start: over.start,
            end: self.in_stored_block(over.end, run),
        })
    }
}

impl InterfaceModel {
    /// Opens or changes the composition with `composing` over `over`.
    pub(super) fn compose(
        &mut self,
        over: TextRange,
        composing: ComposingText,
        applying: &mut Applying<'_, impl LoadedNotebook>,
    ) -> Result<bool, ReadFirst> {
        self.toolbar = ToolbarShowing::Hidden;
        let had_composition = self.composition.is_some();
        let covered = self
            .composition
            .as_ref()
            .and_then(|composition| composition.range_without_it(over, applying.run()));
        let (range, carries_deletion) = if let Some(range) = covered {
            let carries_deletion = self
                .let_go_of_composition()
                .is_some_and(|open| open.finishes_deletion);
            (range, carries_deletion)
        } else {
            self.end_composition(applying)?;
            (over, false)
        };
        let text: String = composing
            .text
            .chars()
            .filter(|character| !matches!(character, '\n' | '\r'))
            .collect();
        if text.is_empty() {
            if range.start != range.end {
                self.replace_range(range, "", applying)?;
            } else if had_composition {
                self.select_from_platform(Selection::caret(range.start));
            }
            return Ok(true);
        }
        let Some((range, deleted)) = self.start_of_composing(range, applying)? else {
            return Ok(true);
        };
        self.open_composition(
            range,
            ComposingText { text, ..composing },
            carries_deletion || deleted,
            applying,
        );
        Ok(true)
    }

    /// Where composing over `range` starts: the range itself within a block, or the caret that deleting it leaves
    /// when it runs across blocks, with whether it deleted.
    fn start_of_composing(
        &mut self,
        range: TextRange,
        applying: &mut Applying<'_, impl LoadedNotebook>,
    ) -> Result<Option<(TextRange, bool)>, ReadFirst> {
        if range.start.block == range.end.block {
            return Ok(Some((range, false)));
        }
        applying.change(ContentChange::EndUndoStep);
        let deleted = self.replace_range(range, "", applying)?;
        let caret = self
            .selection()
            .and_then(|selection| selection.caret_position());
        Ok(caret.map(|caret| {
            (
                TextRange {
                    start: caret,
                    end: caret,
                },
                deleted,
            )
        }))
    }

    fn open_composition(
        &mut self,
        range: TextRange,
        composing: ComposingText,
        finishes_deletion: bool,
        applying: &mut Applying<'_, impl LoadedNotebook>,
    ) {
        let ComposingText {
            text,
            selection_in_text,
            clauses,
        } = composing;
        let (start, end) = (range.start, range.end);
        let selection_before = self.selection();
        let Some(stored) = loaded_block(applying.run(), start.block) else {
            return;
        };
        let replaced_selection = Selection {
            anchor: start,
            head: end,
        };
        let formats = self.typing_formats_at(
            selection_before.unwrap_or(replaced_selection),
            &stored.block,
            start.text_offset,
        );
        let replaced = start.text_offset.get()..end.text_offset.get();
        let Ok(shown) = block_with_text_replaced(&stored.block, replaced.clone(), &text, formats)
        else {
            return;
        };
        let at_text = |offset: usize| {
            let byte = start.text_offset.get() + offset.min(text.len());
            TextOffset::new(shown.text(), byte)
                .ok()
                .map(|text_offset| TextPosition {
                    block: start.block,
                    text_offset,
                })
        };
        let anchor = at_text(selection_in_text.start.0).unwrap_or(start);
        let head = at_text(selection_in_text.end.0).unwrap_or(anchor);
        self.composition = Some(Composition {
            block: start.block,
            replaced,
            text,
            clauses,
            selection_before,
            formats,
            finishes_deletion,
        });
        self.set_selection(Selection { anchor, head });
        applying.ask(Ask::Reveal(head));
    }

    /// Types `text` over `over` when it lies beside the composition in its block, and opens the composition again
    /// over the same text. Gives back whether it did.
    pub(super) fn type_beside_composition(
        &mut self,
        over: TextRange,
        text: &str,
        composition: &Composition,
        applying: &mut Applying<'_, impl LoadedNotebook>,
    ) -> Result<bool, ReadFirst> {
        let composing = composition.in_shown_block();
        let in_block = over.start.block == composition.block && over.end.block == composition.block;
        let before = over.end.text_offset.get() <= composing.start;
        let after = composing.end <= over.start.text_offset.get();
        if !in_block || !(before || after) || text.contains(['\n', '\r']) {
            return Ok(false);
        }
        let selection_in_text = self.selection_in_composing_text(composing);
        let run = applying.run();
        let over = TextRange {
            start: composition.in_stored_block(over.start, run),
            end: composition.in_stored_block(over.end, run),
        };
        self.let_go_of_composition();
        self.replace_range(over, text, applying)?;
        let replaced_moves_by = if before {
            isize::try_from(text.len()).unwrap_or(0)
                - isize::try_from(over.end.text_offset.get() - over.start.text_offset.get())
                    .unwrap_or(0)
        } else {
            0
        };
        let moved = |byte: usize| byte.saturating_add_signed(replaced_moves_by);
        let replaced = moved(composition.replaced.start)..moved(composition.replaced.end);
        let positions = loaded_block(applying.run(), composition.block).and_then(|stored| {
            let at = |byte: usize| {
                TextOffset::new(stored.block.text(), byte)
                    .ok()
                    .map(|text_offset| TextPosition {
                        block: composition.block,
                        text_offset,
                    })
            };
            Some(TextRange {
                start: at(replaced.start)?,
                end: at(replaced.end)?,
            })
        });
        if let Some(positions) = positions {
            self.open_composition(
                positions,
                ComposingText {
                    text: composition.text.clone(),
                    selection_in_text,
                    clauses: composition.clauses.clone(),
                },
                false,
                applying,
            );
        }
        Ok(true)
    }

    fn selection_in_composing_text(&self, composing: Range<usize>) -> InputRange {
        let relative = |position: TextPosition| {
            host_contract::InputOffset(
                position
                    .text_offset
                    .get()
                    .clamp(composing.start, composing.end)
                    - composing.start,
            )
        };
        self.selection()
            .map_or_else(InputRange::default, |selection| InputRange {
                start: relative(selection.anchor),
                end: relative(selection.head),
            })
    }

    /// Ends the composition, putting its text in as one edit, joined to the step before when it finishes a deletion,
    /// and keeps the selection the input method left.
    pub(super) fn end_composition(
        &mut self,
        applying: &mut Applying<'_, impl LoadedNotebook>,
    ) -> Result<bool, ReadFirst> {
        let selection = self.selection();
        let Some(composition) = self.let_go_of_composition() else {
            return Ok(false);
        };
        let Some(stored) = loaded_block(applying.run(), composition.block) else {
            return Ok(true);
        };
        let text = stored.block.text();
        let (Ok(start), Ok(end)) = (
            TextOffset::new(text, composition.replaced.start),
            TextOffset::new(text, composition.replaced.end),
        ) else {
            return Ok(true);
        };
        let at = |text_offset| TextPosition {
            block: composition.block,
            text_offset,
        };
        self.select_from_to(TextRange {
            start: at(start),
            end: at(end),
        });
        let edit = Edit::ReplaceText {
            block: composition.block,
            start,
            end,
            text: composition.text,
            formats: composition.formats,
        };
        let Some(replaced_selection) = self.selection() else {
            return Ok(true);
        };
        let Some(after) =
            applying.edit_reading_notes(&edit, replaced_selection, StepJoining::Alone)?
        else {
            return Ok(true);
        };
        self.set_selection(after);
        if composition.finishes_deletion {
            applying.change(ContentChange::JoinLatestUndoSteps);
        }
        if let Some(selection) = selection {
            self.set_selection(selection);
        }
        if let Some(before) = composition.selection_before {
            self.keep_typing_format_at(before);
        }
        Ok(true)
    }

    /// Ends the composition as [`InterfaceModel::end_composition`] does, for a change of the app's own, and asks to
    /// tell the platform.
    pub(super) fn finish_composition(
        &mut self,
        applying: &mut Applying<'_, impl LoadedNotebook>,
    ) -> Result<bool, ReadFirst> {
        if self.composition.is_none() {
            return Ok(false);
        }
        self.end_composition(applying)?;
        applying.ask(Ask::EndPlatformComposing);
        Ok(true)
    }

    /// Lets go of the composition without putting it in, and puts back the selection from before it.
    pub(super) fn let_go_of_composition(&mut self) -> Option<Composition> {
        let composition = self.composition.take()?;
        if let Some(before) = composition.selection_before {
            self.set_selection(before);
        }
        Some(composition)
    }
}
