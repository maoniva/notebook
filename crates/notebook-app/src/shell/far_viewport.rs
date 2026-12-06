use notebook_drawing::lay_out_block;
use notebook_store::PlaceRequest;
use notebook_view::{EstimatedPlace, NotebookView};

use super::NotebookShell;
use crate::block_layouts::list_numbers;
use crate::settings::SCREENS_KEPT_AROUND_VIEWPORT;

impl NotebookShell {
    pub(super) fn read_far_viewport(&mut self) {
        let holds_a_selection = self
            .model
            .selection()
            .is_some_and(|selection| !selection.is_caret());
        if holds_a_selection || self.library.is_loading_in_place() {
            return;
        }
        let Some(view) = self.view.as_ref().filter(|view| is_far(view)) else {
            return;
        };
        let Some(place) = view.estimated_place(view.viewport_offset()) else {
            return;
        };
        let blocks_per_screen = self.blocks_per_screen();
        self.library.load_around(PlaceRequest {
            note: place.note,
            order: place.order,
            blocks_before: blocks_per_screen,
            blocks_after: blocks_per_screen * 2,
            note_order: self.library.note_order(),
        });
        self.far_read_place = Some(place);
        self.kept_frame.bringing_in_far_place = true;
    }

    pub(super) fn far_read_has_come(&self) -> bool {
        self.far_read_place.is_some() && !self.library.is_loading_in_place()
    }

    pub(super) fn place_far_read(&mut self, amount: Option<usize>) -> usize {
        let Some(estimated) = self.far_read_place.take() else {
            return 0;
        };
        self.let_go_of_layouts_not_loaded();
        let (Some(state), Some(block)) = (self.host_state, self.library.block_at_place()) else {
            return 0;
        };
        let environment = self.text_layout_environment(state, self.model.text_size());
        let loaded = self.library.loaded_blocks();
        let numbers = list_numbers(self.library.list_numbering_before_loaded(), loaded);
        let Some(place) = self.library.place_of(block) else {
            return 0;
        };
        let amount = amount.unwrap_or(loaded.len()).max(1);
        let (mut first, mut last) = (place, place);
        let (mut above, mut below) = self.reach_past_viewport_edges(estimated);
        let mut laid_out = 0;
        let mut index = place;
        loop {
            let note_block = &loaded[index];
            let layout = lay_out_block(
                &mut self.fonts,
                &note_block.block,
                numbers[index],
                environment,
            );
            let height = i64::from(layout.height());
            if index < place {
                above += height;
            } else {
                below += height;
            }
            self.layouts.insert(note_block.block.id(), layout);
            laid_out += 1;
            let Some(upward) = next_side_upward(first > 0, last + 1 < loaded.len(), above, below)
            else {
                break;
            };
            let reaches_viewport_top = above >= 0 || first == 0;
            let reaches_viewport_bottom = below >= 0;
            if laid_out >= amount && reaches_viewport_top && reaches_viewport_bottom {
                break;
            }
            index = if upward {
                first -= 1;
                first
            } else {
                last += 1;
                last
            };
        }
        let run = self.laid_out_run();
        if let Some(view) = self.view.as_mut() {
            view.set_laid_out_run_at(run, block, estimated.top_in_note);
        }
        laid_out
    }

    fn reach_past_viewport_edges(&self, estimated: EstimatedPlace) -> (i64, i64) {
        let viewport_height = i64::from(self.viewport_height());
        let viewport_offset = self.view.as_ref().map_or(0, NotebookView::viewport_offset);
        let block_below_viewport_top = signed(estimated.block_top) - signed(viewport_offset);
        (
            -block_below_viewport_top,
            block_below_viewport_top - viewport_height,
        )
    }
}

const fn next_side_upward(
    blocks_above: bool,
    blocks_below: bool,
    above: i64,
    below: i64,
) -> Option<bool> {
    match (blocks_above, blocks_below) {
        (false, false) => None,
        (true, false) => Some(true),
        (false, true) => Some(false),
        (true, true) => Some(above < below),
    }
}

fn signed(pixels: u64) -> i64 {
    i64::try_from(pixels).unwrap_or(i64::MAX)
}

fn is_far(view: &NotebookView) -> bool {
    let reach = u64::from(view.viewport_height()) * SCREENS_KEPT_AROUND_VIEWPORT;
    let placed = view.laid_out_blocks();
    let (Some(first), Some(last)) = (placed.first(), placed.last()) else {
        return false;
    };
    let laid_out_bottom = last.bottom();
    laid_out_bottom + reach < view.viewport_offset()
        || first.block_top > view.viewport_bottom() + reach
}
