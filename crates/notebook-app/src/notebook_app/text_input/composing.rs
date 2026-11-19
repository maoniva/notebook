use std::ops::Range;

use host_contract::{
    ComposingClause, Composition, HostRequest, InputOffset, InputRange, InputSelection,
    TextInputRequest,
};
use notebook_drawing::{ComposingText, ComposingUnderline, lay_out_block};
use notebook_editing::{Edit, plan_edit};
use notebook_editor::typing_formats;
use notebook_model::{Block, BlockId, Selection, TextOffset, TextPosition};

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
}

impl OpenComposition {
    fn block(&self) -> BlockId {
        self.shown_block.id()
    }

    fn in_shown_block(&self) -> Range<usize> {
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

    /// The range in the input text without the composing text that `range` covers, when it covers all of the
    /// composing text.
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
        let range = match self.range_without_composition(composition.range) {
            Some(range) => {
                self.let_go_of_composition();
                range
            }
            None => {
                self.end_composition();
                composition.range
            }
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
        let Some(start) = self.start_of_composing(range) else {
            return;
        };
        self.open_composition(start, text, composition.selection_in_text, composition.clauses);
    }

    fn start_of_composing(&mut self, range: InputRange) -> Option<(TextPosition, TextPosition)> {
        let (start, end) = self.input_range_positions(range)?;
        if start.block == end.block {
            return Some((start, end));
        }
        self.replace_input_range(range, "");
        let caret = self.selection?.caret_position()?;
        Some((caret, caret))
    }

    fn open_composition(
        &mut self,
        (start, end): (TextPosition, TextPosition),
        text: String,
        selection_in_text: InputRange,
        clauses: Vec<ComposingClause>,
    ) {
        let Some(block) = self.loaded_block(start.block).cloned() else {
            return;
        };
        let edit = Edit::ReplaceText {
            block: start.block,
            start: start.offset,
            end: end.offset,
            text: text.clone(),
            formats: typing_formats(&block, start.offset),
        };
        let selection = Selection {
            anchor: start,
            head: end,
        };
        let Ok(planned) = plan_edit(&edit, self.library.loaded_run(), selection) else {
            return;
        };
        let Some(shown_block) = planned
            .patch
            .put
            .into_iter()
            .map(|note_block| note_block.block)
            .find(|put| put.id() == start.block)
        else {
            return;
        };
        let at_text = |offset: InputOffset| {
            let byte = start.offset.get() + offset.0.min(text.len());
            TextOffset::new(shown_block.text(), byte)
                .ok()
                .map(|offset| TextPosition {
                    block: start.block,
                    offset,
                })
        };
        let anchor = at_text(selection_in_text.start).unwrap_or(start);
        let head = at_text(selection_in_text.end).unwrap_or(anchor);
        self.show_block_as(&shown_block);
        self.composition = Some(OpenComposition {
            replaced: start.offset.get()..end.offset.get(),
            text,
            clauses,
            shown_block,
        });
        self.selection = Some(Selection { anchor, head });
        self.caret_goal = None;
        self.caret_blink.restart(self.last_event_time);
        self.reveal(head);
        self.requests.push(HostRequest::Frame);
    }

    /// Puts the composing text into its block as ordinary text, keeping the selection where it is in it.
    pub(super) fn end_composition(&mut self) {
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
        let selection = self.selection;
        self.selection = Some(Selection {
            anchor: TextPosition {
                block: block_id,
                offset: start,
            },
            head: TextPosition {
                block: block_id,
                offset: end,
            },
        });
        let edit = Edit::ReplaceText {
            block: block_id,
            start,
            end,
            text: composition.text,
            formats: typing_formats(&block, start),
        };
        if self.apply_edit(&edit) {
            self.selection = selection;
        }
        self.requests.push(HostRequest::Frame);
    }

    /// Ends the composition before a change the app makes itself, and asks the host to have its platform let go of
    /// it.
    pub(in crate::notebook_app) fn end_composition_for_own_change(&mut self) {
        if self.composition.is_some() {
            self.end_composition();
            self.requests
                .push(HostRequest::TextInput(TextInputRequest::EndComposing));
        }
    }

    /// Takes the composition away, showing its block as the library holds it, and gives what it was.
    pub(super) fn let_go_of_composition(&mut self) -> Option<OpenComposition> {
        let composition = self.composition.take()?;
        if let Some(block) = self.loaded_block(composition.block()).cloned() {
            self.show_block_as(&block);
        }
        Some(composition)
    }

    /// Replaces `range`, which lies wholly before or after the composing text in its block, keeping the
    /// composition, as Wayland's input methods delete around it. Gives `false`, changing nothing, for any other
    /// range.
    pub(super) fn replace_beside_composition(&mut self, range: InputRange, text: &str) -> bool {
        let (Some(composing), Some(composition)) =
            (self.composing_input_range(), self.composition.clone())
        else {
            return false;
        };
        let block_range = self.input_text().block_range(composition.block());
        let in_block = block_range
            .is_some_and(|block| block.start <= range.start && range.end <= block.end);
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
                composition.text,
                selection_in_text,
                composition.clauses,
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

    /// The composing text as shown, with what to underline, or `None` when there is no composition.
    pub(in crate::notebook_app) fn shown_composing_text(&self) -> Option<ComposingText<'_>> {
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
            text_layout_environment(state),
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
                .cloned()
        });
        if let (Some(view), Some(summary)) = (self.view.as_mut(), summary) {
            view.change_note(summary.id, summary.block_count, height - height_before);
        }
        self.bring_view_up_to_date();
    }
}
