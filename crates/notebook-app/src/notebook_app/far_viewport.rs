use notebook_store::PlaceRequest;
use notebook_view::NotebookView;

use super::NotebookApp;
use crate::block_layouts::lay_out_loaded_blocks;
use crate::environment::text_layout_environment;
use crate::settings::SCREENS_KEPT_AROUND_VIEWPORT;

impl NotebookApp {
    pub(super) fn load_around_far_viewport(&mut self) {
        self.bring_view_up_to_date();
        let holds_a_selection = self
            .selection
            .is_some_and(|selection| !selection.is_caret());
        let Some(view) = self
            .view
            .as_ref()
            .filter(|view| is_far(view) && !holds_a_selection)
        else {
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
        self.library.wait_for_replies();
        self.let_go_of_layouts_not_loaded();
        let (Some(state), Some(block)) = (self.host_state, self.library.block_at_place()) else {
            return;
        };
        lay_out_loaded_blocks(
            &mut self.fonts,
            &mut self.layouts,
            self.library.loaded_blocks(),
            text_layout_environment(state, self.text_size),
        );
        let run = self.laid_out_run();
        if let Some(view) = self.view.as_mut() {
            view.set_laid_out_run_at(run, block, place.top_in_note);
        }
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
