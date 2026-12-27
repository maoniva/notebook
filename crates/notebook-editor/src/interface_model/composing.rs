use std::ops::Range;

use host_contract::{ComposingClause, InputRange};
use notebook_editing::{Edit, LoadedRun, StepJoining, block_with_text_replaced};
use notebook_model::{Block, BlockId, Formats, NoteBlock, TextOffset, TextPosition, TextSelection};

use super::applying::Applying;
use super::{
    Action, Ask, ContentChange, InterfaceModel, LoadedNotebook, ReadFirst, TextRange,
    ToolbarShowing,
};

/// An input method's composing text: shown in a block as if it were typed there, and not in the block until the
/// composition ends.
///
/// It replaces `replaced` of the block's text, from its start to its end in the block as the library holds it. The library holds the block without it until the composition ends,
/// when one edit puts it in, so a composition is one edit and one undo step however many times the input method
/// changes it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Composition {
    replaced: TextRange,
    text: String,
    clauses: Vec<ComposingClause>,
    selection_before: Option<TextSelection>,
    formats: Formats,
    pub(super) finishes_deletion: bool,
}

/// The composing text a [`super::Action::Compose`] carries, and whether opening it finishes a deletion's undo step.
pub struct ComposingText {
    pub text: String,
    pub selection_in_text: InputRange,
    pub clauses: Vec<ComposingClause>,
    pub finishes_deletion: bool,
}

impl Composition {
    /// The block the composing text is in.
    #[must_use]
    pub const fn block(&self) -> BlockId {
        self.replaced.start.block
    }

    /// Where the composing text is in the block as it is shown.
    #[must_use]
    pub const fn in_shown_block(&self) -> Range<usize> {
        let start = self.replaced.start.text_offset.get();
        start..start + self.text.len()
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
        block_with_text_replaced(block, self.replaced_bytes(), &self.text, self.formats)
            .unwrap_or_else(|_| block.clone())
    }

    const fn replaced_bytes(&self) -> Range<usize> {
        self.replaced.start.text_offset.get()..self.replaced.end.text_offset.get()
    }

    fn growth(&self) -> isize {
        isize::try_from(self.text.len()).unwrap_or(isize::MAX)
            - isize::try_from(self.replaced_bytes().len()).unwrap_or(isize::MAX)
    }

    fn in_stored_block(&self, position: TextPosition, run: LoadedRun<'_>) -> TextPosition {
        if position.block != self.block() || position.text_offset.get() < self.in_shown_block().end
        {
            return position;
        }
        let byte = position
            .text_offset
            .get()
            .saturating_add_signed(-self.growth());
        run.block(self.block())
            .and_then(|stored| TextOffset::new(stored.block.text(), byte).ok())
            .map_or(position, |text_offset| {
                TextPosition::new(self.block(), text_offset)
            })
    }

    pub(super) fn range_without_it(
        &self,
        over: TextRange,
        run: LoadedRun<'_>,
    ) -> Option<TextRange> {
        let place = |position: TextPosition| {
            NoteBlock::place_in(run.blocks, position.block)
                .map(|place| (place, position.text_offset.get()))
        };
        let composing = self.in_shown_block();
        let block_place = NoteBlock::place_in(run.blocks, self.block())?;
        let covers = place(over.start)? <= (block_place, composing.start)
            && (block_place, composing.end) <= place(over.end)?;
        covers.then(|| TextRange {
            start: over.start,
            end: self.in_stored_block(over.end, run),
        })
    }
}

impl InterfaceModel {
    /// The input method's open composition.
    #[must_use]
    pub const fn composition(&self) -> Option<&Composition> {
        self.composition.as_ref()
    }

    pub(super) fn compose_from_platform(
        &mut self,
        compose: Action,
        applying: &mut Applying<'_, impl LoadedNotebook>,
    ) -> Result<bool, ReadFirst> {
        let Action::Compose {
            over,
            text,
            selection_in_text,
            clauses,
        } = compose
        else {
            return Ok(false);
        };
        let composing = ComposingText {
            text,
            selection_in_text,
            clauses,
            finishes_deletion: false,
        };
        self.compose(over, composing, applying)
    }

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
            .filter(|character| !Block::LINE_BREAKS.contains(character))
            .collect();
        if text.is_empty() {
            if !range.start.is_at(range.end) {
                self.replace_range(range, "", applying)?;
            } else if had_composition {
                self.select_from_platform(TextSelection::caret(range.start));
            }
            return Ok(true);
        }
        let Some((range, deleted)) = self.start_of_composing(range, applying)? else {
            return Ok(true);
        };
        self.open_composition(
            range,
            ComposingText {
                text,
                finishes_deletion: carries_deletion || deleted,
                ..composing
            },
            applying,
        );
        Ok(true)
    }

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
        applying: &mut Applying<'_, impl LoadedNotebook>,
    ) {
        let ComposingText {
            text,
            selection_in_text,
            clauses,
            finishes_deletion,
        } = composing;
        let (start, end) = (range.start, range.end);
        let selection_before = self.text_selection();
        let Some(stored) = applying.run().block(start.block) else {
            return;
        };
        let replaced_selection = TextSelection {
            anchor: start,
            head: end,
        };
        let formats = self.typing_formats_at(
            selection_before.unwrap_or(replaced_selection),
            &stored.block,
            start.text_offset,
        );
        let replaced = start.text_offset.get()..end.text_offset.get();
        let Ok(shown) = block_with_text_replaced(&stored.block, replaced, &text, formats) else {
            return;
        };
        let at_text = |offset: usize| {
            let byte = start.text_offset.get() + offset.min(text.len());
            TextOffset::new(shown.text(), byte)
                .ok()
                .map(|text_offset| TextPosition::new(start.block, text_offset))
        };
        let anchor = at_text(selection_in_text.start.0).unwrap_or(start);
        let head = at_text(selection_in_text.end.0).unwrap_or(anchor);
        self.composition = Some(Composition {
            replaced: range,
            text,
            clauses,
            selection_before,
            formats,
            finishes_deletion,
        });
        self.set_text_selection(TextSelection { anchor, head });
        applying.ask(Ask::Reveal(head));
    }

    pub(super) fn type_beside_composition(
        &mut self,
        over: TextRange,
        text: &str,
        applying: &mut Applying<'_, impl LoadedNotebook>,
    ) -> Result<bool, ReadFirst> {
        let Some(composition) = self.composition.clone() else {
            return Ok(false);
        };
        let composing = composition.in_shown_block();
        let block = composition.block();
        let in_block = over.start.block == block && over.end.block == block;
        let before = over.end.text_offset.get() <= composing.start;
        let after = composing.end <= over.start.text_offset.get();
        if !in_block || !(before || after) || text.contains(Block::LINE_BREAKS) {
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
        let replaced = composition.replaced_bytes();
        let replaced = moved(replaced.start)..moved(replaced.end);
        let replaced_after_typing = applying.run().block(block).and_then(|stored| {
            let at = |byte: usize| {
                TextOffset::new(stored.block.text(), byte)
                    .ok()
                    .map(|text_offset| TextPosition::new(block, text_offset))
            };
            Some(TextRange {
                start: at(replaced.start)?,
                end: at(replaced.end)?,
            })
        });
        if let Some(replaced_after_typing) = replaced_after_typing {
            self.open_composition(
                replaced_after_typing,
                ComposingText {
                    text: composition.text,
                    selection_in_text,
                    clauses: composition.clauses,
                    finishes_deletion: false,
                },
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
        self.text_selection()
            .map_or_else(InputRange::default, |selection| InputRange {
                start: relative(selection.anchor),
                end: relative(selection.head),
            })
    }

    pub(super) fn end_composition(
        &mut self,
        applying: &mut Applying<'_, impl LoadedNotebook>,
    ) -> Result<bool, ReadFirst> {
        let selection = self.text_selection();
        let Some(composition) = self.let_go_of_composition() else {
            return Ok(false);
        };
        if applying.run().block(composition.block()).is_none() {
            return Ok(true);
        }
        self.select_from_to(composition.replaced);
        let edit = Edit::ReplaceText {
            block: composition.block(),
            start: composition.replaced.start.text_offset,
            end: composition.replaced.end.text_offset,
            text: composition.text,
            formats: composition.formats,
        };
        let Some(replaced_selection) = self.text_selection() else {
            return Ok(true);
        };
        let after = applying.finishing_deletion(composition.finishes_deletion, |applying| {
            applying.undoing_first_edit_to(composition.selection_before, |applying| {
                applying.edit_reading_notes(&edit, replaced_selection, StepJoining::Alone)
            })
        })?;
        let Some(after) = after else {
            return Ok(true);
        };
        self.set_text_selection(after);
        if let Some(selection) = selection {
            self.set_text_selection(selection);
        }
        if let Some(before) = composition.selection_before {
            self.keep_typing_format_at(before);
        }
        Ok(true)
    }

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

    pub(super) fn let_go_of_composition(&mut self) -> Option<Composition> {
        let composition = self.composition.take()?;
        if let Some(before) = composition.selection_before {
            self.set_text_selection(before);
        }
        Some(composition)
    }
}
