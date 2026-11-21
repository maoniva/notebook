use geometry::{Point, Rect, Size};
use host_contract::{
    Capitalize, Composition, HostRequest, InputChanges, InputContentType, InputOffset, InputRange,
    InputSelection, RangeRect, ReturnKey, TextDirection, TextInputDocument, TextInputRequest,
    TextUnit, WritingDirection,
};
use notebook_drawing::caret_rect_where_laid_out;
use notebook_editing::Edit;
use notebook_editor::{InputText, TypedPiece, UnitBoundaries, UnmovedChange, typed_pieces};
use notebook_model::{BlockId, Selection, TextPosition};

use super::NotebookApp;

mod composing;

pub use composing::OpenComposition;

const NOTE_TEXT: InputContentType = InputContentType {
    multiline: true,
    autocorrect: true,
    spellcheck: true,
    capitalize: Capitalize::Sentences,
    return_key: ReturnKey::NewLine,
};

/// The loaded blocks the input text covers, from `first` to `last` in notebook order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InputStretch {
    first: BlockId,
    last: BlockId,
}

impl NotebookApp {
    pub(super) fn start_text_input(&mut self) {
        if self.model.selection().is_some() && !self.text_input_started {
            self.text_input_started = true;
            self.follow_selection_with_input_text();
            self.requests
                .push(HostRequest::TextInput(TextInputRequest::Start {
                    content_type: NOTE_TEXT,
                    scroller: Some(super::scroller::NOTEBOOK_SCROLLER),
                }));
        }
    }

    pub(super) fn follow_drawn_blocks_with_input_text(&mut self) {
        let viewport_place = self
            .view
            .as_ref()
            .map(|view| (view.viewport_offset(), self.drawn_bounce));
        let moved_on_screen = viewport_place != self.input_viewport_place;
        self.input_viewport_place = viewport_place;
        if !self.text_input_started {
            return;
        }
        let stretch = self.stretch_over_screen_and_selection();
        let text_moved = stretch != self.input_stretch && self.composition.is_none();
        if text_moved {
            self.input_stretch = stretch;
        }
        if text_moved || moved_on_screen {
            self.requests
                .push(HostRequest::TextInput(TextInputRequest::Changed(
                    InputChanges {
                        text: text_moved,
                        selection: text_moved,
                        geometry: true,
                    },
                )));
        }
    }

    pub(super) fn place_input_again_after_a_move_within_a_pixel(&mut self) {
        if self.text_input_started {
            self.requests
                .push(HostRequest::TextInput(TextInputRequest::Changed(
                    InputChanges {
                        text: false,
                        selection: false,
                        geometry: true,
                    },
                )));
        }
    }

    pub(super) fn follow_selection_with_input_text(&mut self) {
        if self.composition.is_some() {
            return;
        }
        self.input_stretch = self.stretch_over_screen_and_selection();
    }

    fn stretch_over_screen_and_selection(&self) -> Option<InputStretch> {
        let loaded = self.library.loaded_blocks();
        let place = |block: BlockId| self.library.place_of(block);
        let selection = self.model.selection()?;
        let places: Vec<usize> = self
            .drawn_blocks
            .iter()
            .map(|placed| placed.block)
            .chain([selection.anchor.block, selection.head.block])
            .filter_map(place)
            .collect();
        Some(InputStretch {
            first: loaded[*places.iter().min()?].block.id(),
            last: loaded[*places.iter().max()?].block.id(),
        })
    }

    fn input_text(&self) -> InputText {
        let loaded = self.library.loaded_blocks();
        let place = |block: BlockId| self.library.place_of(block);
        let range = self
            .input_stretch
            .and_then(|stretch| Some(place(stretch.first)?..=place(stretch.last)?));
        let Some(range) = range else {
            return InputText::default();
        };
        InputText::new(
            loaded[range]
                .iter()
                .map(|note_block| (note_block.block.id(), self.shown_text(&note_block.block))),
        )
    }

    fn keep_input_stretch_after_typing(&mut self) {
        let Some(head) = self.model.selection().map(|selection| selection.head.block) else {
            return;
        };
        let place = |block: BlockId| self.library.place_of(block);
        let Some(stretch) = self.input_stretch.as_mut() else {
            return;
        };
        let Some(head_place) = place(head) else {
            return;
        };
        if place(stretch.first).is_none_or(|first| first > head_place) {
            stretch.first = head;
        }
        if place(stretch.last).is_none_or(|last| last < head_place) {
            stretch.last = head;
        }
    }

    fn input_range_positions(&self, range: InputRange) -> Option<(TextPosition, TextPosition)> {
        let input = self.input_text();
        Some((
            input.text_position(range.start)?,
            input.text_position(range.end)?,
        ))
    }

    fn rect_at(&self, position: TextPosition) -> Option<Rect> {
        let view = self.view.as_ref()?;
        let picture = self.bounced_picture(self.host_state?);
        caret_rect_where_laid_out(view, &self.layouts, position, picture)
    }

    fn character_rects_in(&self, input: &InputText, range: InputRange) -> Vec<RangeRect> {
        let text = input.text();
        let start = range.start.0.min(text.len());
        let end = range.end.0.min(text.len());
        text[start..end]
            .char_indices()
            .filter_map(|(byte, character)| {
                let from = InputOffset(start + byte);
                let to = InputOffset(start + byte + character.len_utf8());
                let left = self.rect_at(input.text_position(from)?)?;
                let right = if character == '\n' {
                    left
                } else {
                    self.rect_at(input.text_position(to)?)?
                };
                let width = (right.origin.x - left.origin.x).max(0.0);
                Some(RangeRect {
                    range: InputRange {
                        start: from,
                        end: to,
                    },
                    rect: Rect::new(left.origin, Size::new(width, left.size.height)),
                })
            })
            .collect()
    }
}

impl TextInputDocument for NotebookApp {
    fn text_len(&self) -> InputOffset {
        self.input_text().end()
    }

    fn text_in_range(&self, range: InputRange) -> String {
        let input = self.input_text();
        let text = input.text();
        let mut start = range.start.0.min(text.len());
        let mut end = range.end.0.min(text.len()).max(start);
        while !text.is_char_boundary(start) {
            start -= 1;
        }
        while !text.is_char_boundary(end) {
            end -= 1;
        }
        text[start..end].to_owned()
    }

    fn selection(&self) -> InputSelection {
        self.selection_in_input()
    }

    fn composing_range(&self) -> Option<InputRange> {
        self.composing_input_range()
    }

    fn line_rects(&self, range: InputRange) -> Vec<RangeRect> {
        let input = self.input_text();
        if range.start >= range.end {
            let rect = self.caret_rect(range.start);
            return vec![RangeRect { range, rect }];
        }
        let mut lines: Vec<RangeRect> = Vec::new();
        for character in self.character_rects_in(&input, range) {
            match lines.last_mut() {
                Some(line) if (line.rect.origin.y - character.rect.origin.y).abs() < 0.5 => {
                    line.range.end = character.range.end;
                    line.rect.size.width =
                        character.rect.origin.x + character.rect.size.width - line.rect.origin.x;
                }
                _ => lines.push(character),
            }
        }
        lines
    }

    fn character_rects(&self, range: InputRange) -> Vec<RangeRect> {
        self.character_rects_in(&self.input_text(), range)
    }

    fn caret_rect(&self, offset: InputOffset) -> Rect {
        self.input_text()
            .text_position(offset)
            .map(|position| self.with_head_affinity(position))
            .and_then(|position| self.rect_at(position))
            .unwrap_or_default()
    }

    fn offset_at_point(&self, point: Point) -> InputOffset {
        let input = self.input_text();
        let hit = self
            .placing_caret()
            .and_then(|placing| placing.text_position_at(point))
            .and_then(|position| input.input_offset(position));
        hit.unwrap_or_else(|| {
            let middle = self
                .host_state
                .map_or(0.0, |state| state.area.size.height / 2.0);
            if point.y < middle {
                InputOffset(0)
            } else {
                input.end()
            }
        })
    }

    fn unit_boundary(
        &self,
        offset: InputOffset,
        unit: TextUnit,
        direction: TextDirection,
    ) -> Option<InputOffset> {
        let input = self.input_text();
        self.with_caret_blocks(|blocks| {
            UnitBoundaries {
                input: &input,
                blocks,
            }
            .boundary(offset, unit, direction)
        })
        .flatten()
    }

    fn writing_direction(&self, _offset: InputOffset) -> WritingDirection {
        WritingDirection::LeftToRight
    }

    fn replace_range(&mut self, range: InputRange, text: &str) {
        let Some(range) = self.input_range_after_reading_selection(range) else {
            return;
        };
        self.hide_toolbar();
        if self.composition.is_some() {
            if let Some(range) = self.range_without_composition(range) {
                let finishes_deletion = self
                    .let_go_of_composition()
                    .is_some_and(|composition| composition.finishes_deletion());
                self.library.end_undo_step();
                if self.replace_input_range(range, text) && finishes_deletion {
                    self.library.join_latest_undo_steps();
                }
                self.library.end_undo_step();
                return;
            }
            if self.replace_beside_composition(range, text) {
                return;
            }
            self.end_composition();
        }
        self.replace_input_range(range, text);
    }

    fn set_composing(&mut self, mut composition: Composition) {
        let Some(range) = self.input_range_after_reading_selection(composition.range) else {
            return;
        };
        composition.range = range;
        self.hide_toolbar();
        self.compose(composition);
    }

    fn end_composing(&mut self) {
        self.end_composition();
    }

    fn set_selection(&mut self, selection: InputSelection) {
        let selection_before = self.model.selection();
        self.set_input_selection(selection);
        if self.model.selection() != selection_before {
            self.hide_toolbar();
        }
    }
}

impl NotebookApp {
    fn replace_input_range(&mut self, range: InputRange, text: &str) -> bool {
        let Some((start, end)) = self.input_range_positions(range) else {
            return false;
        };
        self.load_blocks_beside(start);
        self.load_blocks_beside(end);
        let before = self.model.selection();
        self.select_from_to(start, end);
        let joined = self.is_one_line_break(start, end);
        if joined && !self.apply_edit(&Edit::JoinBlock { block: end.block }) {
            if let Some(before) = before {
                self.apply_unmoved(UnmovedChange::SetSelection(before));
            }
            return false;
        }
        let mut pieces = typed_pieces(text);
        if pieces.is_empty() {
            pieces.push(TypedPiece::Text(String::new()));
        }
        let typed = self.type_pieces(&pieces);
        self.keep_input_stretch_after_typing();
        self.caret_blink.restart(self.last_event_time);
        if let Some(selection) = self.model.selection() {
            self.reveal(selection.head);
        }
        self.requests.push(HostRequest::Frame);
        joined || typed
    }

    pub(super) fn selection_in_input(&self) -> InputSelection {
        let input = self.input_text();
        let offset_of = |position| input.input_offset(position).unwrap_or_default();
        self.model
            .selection()
            .map_or_else(InputSelection::default, |selection| InputSelection {
                anchor: offset_of(selection.anchor),
                head: offset_of(selection.head),
            })
    }

    fn set_input_selection(&mut self, selection: InputSelection) {
        let input = self.input_text();
        let (Some(anchor), Some(head)) = (
            input.text_position(selection.anchor),
            input.text_position(selection.head),
        ) else {
            return;
        };
        let (anchor, head) = self.model.selection().map_or((anchor, head), |kept| {
            let keep =
                |set: TextPosition, kept: TextPosition| if set.is_at(kept) { kept } else { set };
            (keep(anchor, kept.anchor), keep(head, kept.head))
        });
        self.apply_unmoved(UnmovedChange::LetGoOfTypingFormatUnless(Selection {
            anchor,
            head,
        }));
        self.apply_unmoved(UnmovedChange::SetSelection(Selection { anchor, head }));
        self.caret_blink.restart(self.last_event_time);
        self.requests.push(HostRequest::Frame);
    }
}

impl NotebookApp {
    fn with_head_affinity(&self, position: TextPosition) -> TextPosition {
        self.model
            .selection()
            .map(|selection| selection.head)
            .filter(|head| head.is_at(position))
            .unwrap_or(position)
    }

    fn is_one_line_break(&self, start: TextPosition, end: TextPosition) -> bool {
        let input = self.input_text();
        let next_after_start = input
            .blocks()
            .skip_while(|block| *block != start.block)
            .nth(1);
        let start_is_block_end = input
            .block_range(start.block)
            .zip(input.input_offset(start))
            .is_some_and(|(range, offset)| range.end == offset);
        next_after_start == Some(end.block) && start_is_block_end && end.text_offset.get() == 0
    }
}
