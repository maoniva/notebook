use std::ops::Range;

use geometry::Rect;
use host_contract::{
    ComposingClause, Composition, HostRequest, InputOffset, InputRange, InputSelection,
    TextInputRequest,
};
use notebook_drawing::{
    ComposingText, ComposingUnderline, ViewportPicture, composing_underlines, lay_out_block,
};
use notebook_editing::{Edit, StepJoining, plan_edit};
use notebook_model::{Block, BlockId, Formats, Selection, TextOffset, TextPosition};

use crate::environment::text_layout_environment;
use crate::notebook_app::NotebookApp;

/// Composing text that is shown in a block but not yet in it: it replaces `replaced` of the block's text, and
/// the block is laid out and drawn as `shown_block`, with the composing text in it.
///
/// The library holds the block without it until the composition ends, when one edit puts it in, so a composition
/// is one edit however many times the input method changes it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OpenComposition {
    replaced: Range<usize>,
    text: String,
    clauses: Vec<ComposingClause>,
    shown_block: Block,
    selection_before: Option<Selection>,
    formats: Formats,
    finishes_deletion: bool,
}

struct NewComposingText {
    text: String,
    selection_in_text: InputRange,
    clauses: Vec<ComposingClause>,
    finishes_deletion: bool,
}

impl OpenComposition {
    /// Whether the composition began by deleting a selection across blocks, so that putting it in finishes that
    /// deletion's undo step.
    pub const fn finishes_deletion(&self) -> bool {
        self.finishes_deletion
    }

    const fn block(&self) -> BlockId {
        self.shown_block.id()
    }

    const fn in_shown_block(&self) -> Range<usize> {
        self.replaced.start..self.replaced.start + self.text.len()
    }

    fn growth(&self) -> isize {
        isize::try_from(self.text.len()).unwrap_or(isize::MAX)
            - isize::try_from(self.replaced.len()).unwrap_or(isize::MAX)
    }
}

impl NotebookApp {
    pub(super) fn shown_text<'a>(&'a self, block: &'a Block) -> &'a str {
        match &self.composition {
            Some(composition) if composition.block() == block.id() => {
                composition.shown_block.text()
            }
            _ => block.text(),
        }
    }

    pub(super) fn composing_input_range(&self) -> Option<InputRange> {
        let composition = self.composition.as_ref()?;
        let block_start = self.input_text().block_range(composition.block())?.start.0;
        let in_block = composition.in_shown_block();
        Some(InputRange {
            start: InputOffset(block_start + in_block.start),
            end: InputOffset(block_start + in_block.end),
        })
    }

    pub(super) fn range_without_composition(&self, range: InputRange) -> Option<InputRange> {
        let composing = self.composing_input_range()?;
        let growth = self.composition.as_ref()?.growth();
        (range.start <= composing.start && composing.end <= range.end).then(|| InputRange {
            start: range.start,
            end: InputOffset(range.end.0.saturating_add_signed(-growth)),
        })
    }

    pub(super) fn compose(&mut self, composition: Composition) {
        let had_composition = self.composition.is_some();
        let (range, carries_deletion) =
            if let Some(range) = self.range_without_composition(composition.range) {
                let carries_deletion = self
                    .let_go_of_composition()
                    .is_some_and(|open| open.finishes_deletion);
                (range, carries_deletion)
            } else {
                self.end_composition();
                (composition.range, false)
            };
        let text: String = composition
            .text
            .chars()
            .filter(|character| !matches!(character, '\n' | '\r'))
            .collect();
        if text.is_empty() {
            if range.start < range.end {
                self.replace_input_range(range, "");
            } else if had_composition {
                self.set_input_selection(InputSelection {
                    anchor: range.start,
                    head: range.start,
                });
            }
            return;
        }
        let Some((start, deleted)) = self.start_of_composing(range) else {
            return;
        };
        self.open_composition(
            start,
            NewComposingText {
                text,
                selection_in_text: composition.selection_in_text,
                clauses: composition.clauses,
                finishes_deletion: carries_deletion || deleted,
            },
        );
    }

    fn start_of_composing(
        &mut self,
        range: InputRange,
    ) -> Option<((TextPosition, TextPosition), bool)> {
        let (start, end) = self.input_range_positions(range)?;
        if start.block == end.block {
            return Some(((start, end), false));
        }
        self.library.end_undo_step();
        let deleted = self.replace_input_range(range, "");
        let caret = self.selection?.caret_position()?;
        Some(((caret, caret), deleted))
    }

    fn open_composition(
        &mut self,
        (start, end): (TextPosition, TextPosition),
        composing: NewComposingText,
    ) {
        let NewComposingText {
            text,
            selection_in_text,
            clauses,
            finishes_deletion,
        } = composing;
        let selection_before = self.selection;
        let Some((shown_block, formats)) = self.block_shown_composing((start, end), &text) else {
            return;
        };
        let at_text = |offset: InputOffset| {
            let byte = start.text_offset.get() + offset.0.min(text.len());
            TextOffset::new(shown_block.text(), byte)
                .ok()
                .map(|offset| TextPosition {
                    block: start.block,
                    text_offset: offset,
                })
        };
        let anchor = at_text(selection_in_text.start).unwrap_or(start);
        let head = at_text(selection_in_text.end).unwrap_or(anchor);
        self.show_block_as(&shown_block);
        self.composition = Some(OpenComposition {
            replaced: start.text_offset.get()..end.text_offset.get(),
            text,
            clauses,
            shown_block,
            selection_before,
            formats,
            finishes_deletion,
        });
        self.selection = Some(Selection { anchor, head });
        self.caret_goal = None;
        self.caret_blink.restart(self.last_event_time);
        self.reveal(head);
        self.requests.push(HostRequest::Frame);
    }

    fn block_shown_composing(
        &self,
        (start, end): (TextPosition, TextPosition),
        text: &str,
    ) -> Option<(Block, Formats)> {
        let block = self.loaded_block(start.block)?;
        let selection = Selection {
            anchor: start,
            head: end,
        };
        let formats = self.typing_format(
            self.selection.unwrap_or(selection),
            block,
            start.text_offset,
        );
        let edit = Edit::ReplaceText {
            block: start.block,
            start: start.text_offset,
            end: end.text_offset,
            text: text.to_owned(),
            formats,
        };
        let planned = plan_edit(&edit, self.library.loaded_run(), selection).ok()?;
        let shown_block = planned
            .patch
            .put
            .into_iter()
            .map(|note_block| note_block.block)
            .find(|put| put.id() == start.block)?;
        Some((shown_block, formats))
    }

    pub(super) fn end_composition(&mut self) {
        let selection = self.selection;
        let Some(composition) = self.let_go_of_composition() else {
            return;
        };
        let block_id = composition.block();
        let Some(block) = self.loaded_block(block_id).cloned() else {
            return;
        };
        let (Ok(start), Ok(end)) = (
            TextOffset::new(block.text(), composition.replaced.start),
            TextOffset::new(block.text(), composition.replaced.end),
        ) else {
            return;
        };
        let at = |offset| TextPosition {
            block: block_id,
            text_offset: offset,
        };
        let backward = Selection {
            anchor: at(end),
            head: at(start),
        };
        if self.selection != Some(backward) {
            self.selection = Some(Selection {
                anchor: at(start),
                head: at(end),
            });
        }
        let edit = Edit::ReplaceText {
            block: block_id,
            start,
            end,
            text: composition.text,
            formats: composition.formats,
        };
        let finishes_deletion = composition.finishes_deletion;
        if self.apply_edit_joining(&edit, StepJoining::Alone) {
            if finishes_deletion {
                self.library.join_latest_undo_steps();
            }
            self.selection = selection;
            if let Some(before) = composition.selection_before {
                self.keep_typing_format_at(before);
            }
        }
        self.requests.push(HostRequest::Frame);
    }

    pub(in crate::notebook_app) fn end_composition_for_own_change(&mut self) {
        if self.composition.is_some() {
            self.end_composition();
            self.requests
                .push(HostRequest::TextInput(TextInputRequest::EndComposing));
        }
    }

    pub(super) fn let_go_of_composition(&mut self) -> Option<OpenComposition> {
        let composition = self.composition.take()?;
        if let Some(block) = self.loaded_block(composition.block()).cloned() {
            self.show_block_as(&block);
        }
        if composition.selection_before.is_some() {
            self.selection = composition.selection_before;
        }
        Some(composition)
    }

    pub(super) fn replace_beside_composition(&mut self, range: InputRange, text: &str) -> bool {
        let (Some(composing), Some(composition)) =
            (self.composing_input_range(), self.composition.clone())
        else {
            return false;
        };
        let block_range = self.input_text().block_range(composition.block());
        let in_block =
            block_range.is_some_and(|block| block.start <= range.start && range.end <= block.end);
        let before = range.end <= composing.start;
        let after = composing.end <= range.start;
        if !in_block || !(before || after) || text.contains(['\n', '\r']) {
            return false;
        }
        let selection_in_text = self.selection_in_composing_text(composing);
        let shift = |offset: InputOffset| {
            if after {
                InputOffset(offset.0.saturating_add_signed(-composition.growth()))
            } else {
                offset
            }
        };
        self.let_go_of_composition();
        let range = InputRange {
            start: shift(range.start),
            end: shift(range.end),
        };
        self.replace_input_range(range, text);
        let replaced_moves_by = if before {
            isize::try_from(text.len()).unwrap_or(0)
                - isize::try_from(range.end.0 - range.start.0).unwrap_or(0)
        } else {
            0
        };
        let Some(block_start) = self
            .input_text()
            .block_range(composition.block())
            .map(|block| block.start.0)
        else {
            return true;
        };
        let replaced = InputRange {
            start: InputOffset(
                (block_start + composition.replaced.start).saturating_add_signed(replaced_moves_by),
            ),
            end: InputOffset(
                (block_start + composition.replaced.end).saturating_add_signed(replaced_moves_by),
            ),
        };
        if let Some(positions) = self.input_range_positions(replaced) {
            self.open_composition(
                positions,
                NewComposingText {
                    text: composition.text,
                    selection_in_text,
                    clauses: composition.clauses,
                    finishes_deletion: false,
                },
            );
        }
        true
    }

    fn selection_in_composing_text(&self, composing: InputRange) -> InputRange {
        let selection = self.selection_in_input();
        let relative = |offset: InputOffset| {
            InputOffset(offset.0.clamp(composing.start.0, composing.end.0) - composing.start.0)
        };
        InputRange {
            start: relative(selection.anchor),
            end: relative(selection.head),
        }
    }

    pub(in crate::notebook_app) fn composing_underlines(
        &self,
        picture: ViewportPicture,
    ) -> Vec<Rect> {
        let (Some(composing), Some(view)) = (self.shown_composing_text(), self.view.as_ref())
        else {
            return Vec::new();
        };
        composing_underlines(view, &self.layouts, &composing, picture)
    }

    fn shown_composing_text(&self) -> Option<ComposingText<'_>> {
        let composition = self.composition.as_ref()?;
        let start = composition.replaced.start;
        let underlines = if composition.clauses.is_empty() {
            vec![ComposingUnderline {
                text: composition.in_shown_block(),
                active: false,
            }]
        } else {
            composition
                .clauses
                .iter()
                .map(|clause| ComposingUnderline {
                    text: start + clause.range.start.0..start + clause.range.end.0,
                    active: clause.active,
                })
                .collect()
        };
        Some(ComposingText {
            block: composition.block(),
            text: composition.shown_block.text(),
            underlines,
        })
    }

    fn show_block_as(&mut self, block: &Block) {
        let Some(state) = self.host_state else {
            return;
        };
        let id = block.id();
        let list_number = self
            .layouts
            .get(&id)
            .and_then(notebook_drawing::BlockLayout::list_number);
        let layout = lay_out_block(
            &mut self.fonts,
            block,
            list_number,
            text_layout_environment(state, self.text_size),
        );
        let height = i64::from(layout.height());
        let height_before = self
            .layouts
            .insert(id, layout)
            .map_or(0, |before| i64::from(before.height()));
        let note = self
            .library
            .loaded_blocks()
            .iter()
            .find(|note_block| note_block.block.id() == id)
            .map(|note_block| note_block.note);
        let summary = note.and_then(|note| {
            self.library
                .notebook()?
                .notes
                .iter()
                .find(|summary| summary.id == note)
                .copied()
        });
        if let (Some(view), Some(summary)) = (self.view.as_mut(), summary) {
            view.change_note(summary.id, summary.block_count, height - height_before);
        }
        self.bring_view_up_to_date();
    }
}
