use notebook_drawing::lay_out_block;
use notebook_store::PlaceRequest;
use notebook_view::NotebookView;

use super::NotebookApp;
use crate::block_layouts::list_numbers;
use crate::environment::text_layout_environment;
use crate::settings::SCREENS_KEPT_AROUND_VIEWPORT;

impl NotebookApp {
    pub(super) fn read_far_viewport(&mut self) {
        let holds_a_selection = self
            .selection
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
        });
        self.far_read_top_in_note = Some(place.top_in_note);
        self.kept_frame.bringing_in_far_place = true;
    }

    pub(super) fn far_read_has_come(&self) -> bool {
        self.far_read_top_in_note.is_some() && !self.library.is_loading_in_place()
    }

    pub(super) fn place_far_read(&mut self, amount: Option<usize>) -> usize {
        let Some(top_in_note) = self.far_read_top_in_note.take() else {
            return 0;
        };
        self.let_go_of_layouts_not_loaded();
        let (Some(state), Some(block)) = (self.host_state, self.library.block_at_place()) else {
            return 0;
        };
        let environment = text_layout_environment(state, self.text_size);
        let viewport_height = i64::from(self.viewport_height());
        let loaded = self.library.loaded_blocks();
        let numbers = list_numbers(loaded);
        let Some(place) = loaded
            .iter()
            .position(|note_block| note_block.block.id() == block)
        else {
            return 0;
        };
        let amount = amount.unwrap_or(loaded.len()).max(1);
        let (mut first, mut last) = (place, place);
        let (mut above, mut below) = (0, -viewport_height);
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
            let reaches_viewport_bottom = below >= 0;
            if laid_out >= amount && reaches_viewport_bottom {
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
            view.set_laid_out_run_at(run, block, top_in_note);
        }
        laid_out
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

fn is_far(view: &NotebookView) -> bool {
    let reach = u64::from(view.viewport_height()) * SCREENS_KEPT_AROUND_VIEWPORT;
    let placed = view.laid_out_blocks();
    let (Some(first), Some(last)) = (placed.first(), placed.last()) else {
        return false;
    };
    let laid_out_bottom = last.block_top + u64::from(last.height);
    laid_out_bottom + reach < view.viewport_offset()
        || first.block_top > view.viewport_bottom() + reach
}
