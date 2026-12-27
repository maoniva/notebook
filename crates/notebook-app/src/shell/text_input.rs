use geometry::{Point, Rect, Size};
use host_contract::{
    Capitalize, Composition, HostRequest, InputChanges, InputContentType, InputOffset, InputRange,
    InputSelection, RangeRect, ReturnKey, TextDirection, TextInputDocument, TextInputRequest,
    TextUnit, WritingDirection,
};
use notebook_drawing::caret_rect_where_laid_out;
use notebook_editor::{
    Action, CaretAfterReplacements, InputText, Replacement, TextRange, UnitBoundaries,
};
use notebook_model::{Block, BlockId, TextPosition, TextSelection};

use super::NotebookShell;
use crate::caret_placing::NotesShift;
use notebook_view::{NotebookView, PlacedBlock};
use part_timing::time_part;

mod composing;

const READ_SELECTION_AND_FIND_POSITIONS: &str = "read_selection_and_find_positions";
const WAIT_FOR_STORAGE: &str = "wait_for_storage";
const APPLY_TYPED_TEXT: &str = "apply_typed_text";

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

impl NotebookShell {
    pub(super) fn start_text_input(&mut self) {
        if self.model.text_selection().is_some()
            && self.model.notebook_view_focused()
            && !self.text_input_started
        {
            self.text_input_started = true;
            self.follow_selection_with_input_text();
            self.requests
                .push(HostRequest::TextInput(TextInputRequest::Start {
                    content_type: NOTE_TEXT,
                    scroller: Some(super::notebook_view_scrolling::NOTEBOOK_SCROLLER),
                }));
        }
    }

    pub(super) fn stop_text_input(&mut self) {
        if !self.text_input_started {
            return;
        }
        if self.platform_runs_selection_gestures() {
            self.apply_action(Action::EndSelection, self.last_event_time);
        }
        self.text_input_started = false;
        self.requests
            .push(HostRequest::TextInput(TextInputRequest::Stop));
    }

    pub(super) fn end_composition_and_stop_text_input(&mut self) {
        if !self.text_input_started {
            return;
        }
        self.end_composition_for_own_change();
        self.stop_text_input();
    }

    pub(super) fn end_composition_and_hand_text_input_to_a_kit_field(&mut self) {
        if !self.text_input_started {
            return;
        }
        self.end_composition_for_own_change();
        self.text_input_started = false;
    }

    pub(super) fn raise_keyboard(&mut self) {
        if self.text_input_started {
            self.requests
                .push(HostRequest::TextInput(TextInputRequest::RaiseKeyboard));
        } else {
            self.focus_request_with_raise.raise_keyboard_on_arrival();
        }
    }

    pub(super) fn follow_shown_blocks_with_input_text(&mut self, shift: NotesShift) {
        let viewport_place = self
            .view
            .as_ref()
            .map(|view| (view.viewport_offset(), shift));
        let moved_on_screen = viewport_place != self.input_viewport_place;
        self.input_viewport_place = viewport_place;
        if !self.text_input_started {
            self.text_input_owed_a_change = false;
            return;
        }
        let shown = self
            .view
            .as_ref()
            .map(NotebookView::blocks_in_viewport)
            .unwrap_or_default();
        let stretch = self.stretch_over_screen_and_selection(&shown);
        let composing = self.model.composition().is_some();
        let text_moved = stretch != self.input_stretch && !composing;
        if text_moved {
            self.input_stretch = stretch;
        }
        let tells_owed_change = self.text_input_owed_a_change && !composing;
        if tells_owed_change {
            self.text_input_owed_a_change = false;
        }
        let text_changed = text_moved || tells_owed_change;
        if text_changed || moved_on_screen {
            self.requests
                .push(HostRequest::TextInput(TextInputRequest::Changed(
                    InputChanges {
                        text: text_changed,
                        selection: text_changed,
                        geometry: true,
                    },
                )));
        }
    }

    pub(super) fn place_input_again_after_a_move_within_a_device_pixel(&mut self) {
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
        if self.model.composition().is_some() {
            return;
        }
        self.input_stretch = self.stretch_over_screen_and_selection(&self.last_frame.blocks);
    }

    fn stretch_over_screen_and_selection(&self, shown: &[PlacedBlock]) -> Option<InputStretch> {
        let loaded = self.library.loaded_blocks();
        let place = |block: BlockId| self.library.place_of(block);
        let selection = self.model.text_selection()?;
        let places: Vec<usize> = shown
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
        let shown = self.shown_composing_block();
        InputText::new(loaded[range].iter().map(|note_block| {
            let block = &note_block.block;
            let text = match &shown {
                Some(shown) if shown.id() == block.id() => shown.text(),
                _ => block.text(),
            };
            (block.id(), text)
        }))
    }

    pub(super) fn blocks_kept_loaded(&self) -> Vec<BlockId> {
        let mut kept = self.model.composing_and_selected_blocks();
        if self.model.composition().is_some()
            && let Some(stretch) = self.input_stretch
        {
            kept.extend([stretch.first, stretch.last]);
        }
        kept
    }

    pub(super) fn keep_input_stretch_after_typing(&mut self) {
        let Some(head) = self
            .model
            .text_selection()
            .map(|selection| selection.head.block)
        else {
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

    fn input_range_positions(&self, range: InputRange) -> Option<TextRange> {
        let input = self.input_text();
        Some(TextRange {
            start: input.text_position(range.start)?,
            end: input.text_position(range.end)?,
        })
    }

    fn rect_at(&self, position: TextPosition) -> Option<Rect> {
        let view = self.view.as_ref()?;
        let picture = self.bounced_picture(self.host_state.as_ref()?);
        caret_rect_where_laid_out(view, &self.layouts, position, picture)
    }

    fn character_rects_in(&self, input: &InputText, range: InputRange) -> Vec<RangeRect> {
        let text = input.text();
        let start = range.start.0.min(text.len());
        let end = range.end.0.min(text.len());
        let line_break_width = self.typography().line_break_width;
        text[start..end]
            .char_indices()
            .filter_map(|(byte, character)| {
                let from = InputOffset(start + byte);
                let to = InputOffset(start + byte + character.len_utf8());
                let left = self.rect_at(input.text_position(from)?)?;
                let width = if character == '\n' {
                    f32::from(line_break_width)
                } else {
                    let right = self.rect_at(input.text_position(to)?)?;
                    (right.origin.x - left.origin.x).max(0.0)
                };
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

impl TextInputDocument for NotebookShell {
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
                .as_ref()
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

    fn has_step_to_undo(&self) -> bool {
        self.model.composition().is_some() || self.library.has_step_to_undo()
    }

    fn has_step_to_redo(&self) -> bool {
        self.model.composition().is_none() && self.library.has_step_to_redo()
    }

    fn replace_range(&mut self, range: InputRange, text: &str) {
        self.replace_input(range, |over| typing(over, text));
    }

    fn replace_range_as_own_step(&mut self, range: InputRange, text: &str) {
        let puts_in_a_word = self.model.composition().is_none()
            && !text.is_empty()
            && !text.contains(Block::LINE_BREAKS);
        self.replace_input(range, |over| {
            let over_a_word = over.start.block == over.end.block && !over.start.is_at(over.end);
            if puts_in_a_word && over_a_word {
                word_put_in_by_platform(over, text)
            } else {
                typing(over, text)
            }
        });
    }

    fn set_composing(&mut self, composition: Composition) {
        if composition.text.is_empty() && self.model.composition().is_none() {
            return;
        }
        self.close_open_menu();
        let Some(range) = self.input_range_after_reading_selection(composition.range) else {
            return;
        };
        let Some(over) = self.input_range_positions(range) else {
            self.hide_toolbar();
            return;
        };
        let deletes = over.start.block != over.end.block
            || (!over.start.is_at(over.end)
                && composition.text.chars().all(|c| matches!(c, '\n' | '\r')));
        if deletes {
            self.wait_for_storage();
        }
        self.apply_action(
            Action::Compose {
                over,
                text: composition.text,
                selection_in_text: composition.selection_in_text,
                clauses: composition.clauses,
            },
            self.last_event_time,
        );
    }

    fn end_composing(&mut self) {
        self.apply_action(Action::EndComposing, self.last_event_time);
    }

    fn set_selection(&mut self, selection: InputSelection) {
        let input = self.input_text();
        if let (Some(anchor), Some(head)) = (
            input.text_position(selection.anchor),
            input.text_position(selection.head),
        ) {
            self.apply_action(
                Action::SelectFromPlatform(TextSelection { anchor, head }),
                self.last_event_time,
            );
        }
    }
}

fn typing(over: TextRange, text: &str) -> Action {
    Action::Type {
        over,
        text: text.to_owned(),
    }
}

fn word_put_in_by_platform(over: TextRange, text: &str) -> Action {
    Action::MakeReplacements {
        replacements: vec![Replacement {
            over,
            text: text.to_owned(),
        }],
        caret: CaretAfterReplacements::AfterNewText,
        known_to_text_input: true,
    }
}

impl NotebookShell {
    fn replace_input(&mut self, range: InputRange, replacing: impl FnOnce(TextRange) -> Action) {
        self.close_open_menu();
        let Some(text_positions_of_range) = time_part(READ_SELECTION_AND_FIND_POSITIONS, || {
            self.input_range_after_reading_selection(range)
                .map(|range| self.input_range_positions(range))
        }) else {
            return;
        };
        let Some(over) = text_positions_of_range else {
            self.hide_toolbar();
            return;
        };
        time_part(WAIT_FOR_STORAGE, || self.wait_for_storage());
        time_part(APPLY_TYPED_TEXT, || {
            self.apply_action(replacing(over), self.last_event_time)
        });
    }

    pub(super) fn selection_in_input(&self) -> InputSelection {
        let input = self.input_text();
        let offset_of = |position| input.input_offset(position).unwrap_or_default();
        self.model
            .text_selection()
            .map_or_else(InputSelection::default, |selection| InputSelection {
                anchor: offset_of(selection.anchor),
                head: offset_of(selection.head),
            })
    }
}

impl NotebookShell {
    fn with_head_affinity(&self, position: TextPosition) -> TextPosition {
        self.model
            .text_selection()
            .map(|selection| selection.head)
            .filter(|head| head.is_at(position))
            .unwrap_or(position)
    }
}
