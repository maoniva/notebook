use notebook_model::BlockId;
use notebook_store::Direction;
use notebook_view::NotebookView;

use super::NotebookApp;
use crate::settings::{SCREENS_KEPT_AROUND_VIEWPORT, SCREENS_LOADED_AROUND_VIEWPORT};

impl NotebookApp {
    pub(super) fn load_around_viewport(&mut self) {
        self.load_around_far_viewport();
        loop {
            self.bring_view_up_to_date();
            let Some(view) = self.view.as_ref() else {
                return;
            };
            let wanted = u64::from(view.viewport_height()) * SCREENS_LOADED_AROUND_VIEWPORT;
            let (above, below) = laid_out_reach(view);
            let blocks_per_screen = self.blocks_per_screen();
            if above < wanted {
                self.library
                    .read_more(Direction::Backward, blocks_per_screen);
            }
            if below < wanted {
                self.library
                    .read_more(Direction::Forward, blocks_per_screen);
            }
            if !self.library.is_waiting() {
                break;
            }
        }
        self.let_go_of_far_blocks();
    }

    fn let_go_of_far_blocks(&mut self) {
        let Some(view) = self.view.as_ref() else {
            return;
        };
        let kept = u64::from(view.viewport_height()) * SCREENS_KEPT_AROUND_VIEWPORT;
        let keep_from = view.viewport_offset().saturating_sub(kept);
        let keep_to = view.viewport_bottom() + kept;
        let placed = view.laid_out_blocks();
        let far_above = placed
            .iter()
            .take_while(|block| block.block_top + u64::from(block.height) <= keep_from)
            .count();
        let far_below = placed
            .iter()
            .rev()
            .take_while(|block| block.block_top >= keep_to)
            .count();
        if far_above + far_below == 0 {
            return;
        }
        let blocks: Vec<BlockId> = placed.iter().map(|block| block.block).collect();
        let dropped_above = self
            .library
            .unload(Direction::Backward, far_above, self.selection);
        let dropped_below = self
            .library
            .unload(Direction::Forward, far_below, self.selection);
        let far_blocks = blocks[..dropped_above]
            .iter()
            .chain(&blocks[blocks.len() - dropped_below..]);
        for &block in far_blocks {
            self.layouts.remove(&block);
        }
        self.bring_view_up_to_date();
    }
}

fn laid_out_reach(view: &NotebookView) -> (u64, u64) {
    let placed = view.laid_out_blocks();
    let above = placed.first().map_or(0, |first| {
        view.viewport_offset().saturating_sub(first.block_top)
    });
    let below = placed.last().map_or(0, |last| {
        (last.block_top + u64::from(last.height)).saturating_sub(view.viewport_bottom())
    });
    (above, below)
}
