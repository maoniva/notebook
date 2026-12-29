use host_contract::{HostRequest, HostTime};
use notebook_drawing::lay_out_block;
use notebook_model::BlockId;
use notebook_store::Direction;
use notebook_view::{MOST_SCREENS_READ_AHEAD, NotebookView};

use super::NotebookShell;
use crate::block_layouts::LayingOut;
use crate::settings::SCREENS_KEPT_AROUND_VIEWPORT;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct LaidOutStretch {
    first: usize,
    last: usize,
    loaded: usize,
}

impl LaidOutStretch {
    const fn blocks_left_above(self) -> bool {
        self.first > 0
    }

    const fn blocks_left_below(self) -> bool {
        self.last + 1 < self.loaded
    }

    const fn blocks_left(self) -> bool {
        self.blocks_left_above() || self.blocks_left_below()
    }
}

impl NotebookShell {
    pub(super) fn blocks_per_screen(&self) -> u32 {
        self.viewport_height()
            .div_ceil(u32::from(self.body_line_height().max(1)))
            + 1
    }

    pub(super) fn load_around_viewport(&mut self, time: HostTime) {
        if let Some(view) = self.view.as_ref() {
            self.scroll_speed.follow(time.0, view.scrolled_distance());
        }
        self.layout_amount_left_in_frame = Some(self.blocks_laid_out_in_a_frame);
        self.follow_storage(LayingOut::OnlyBlocksLaidOut);
        loop {
            self.read_far_viewport();
            let amount_left = self.layout_amount_left_in_frame.unwrap_or(0);
            let laid_out = self.lay_out_nearest_viewport(amount_left);
            self.layout_amount_left_in_frame = Some(amount_left - laid_out);
            self.let_go_of_far_blocks();
            self.read_ahead();
            if !self.follow_storage(LayingOut::OnlyBlocksLaidOut) {
                break;
            }
        }
        self.layout_amount_left_in_frame = None;
        if self
            .laid_out_stretch()
            .is_some_and(LaidOutStretch::blocks_left)
        {
            self.requests.push(HostRequest::Frame);
        }
    }

    fn laid_out_stretch(&self) -> Option<LaidOutStretch> {
        let loaded = self.library.loaded_blocks();
        let is_laid_out = |note_block: &notebook_store::NoteBlock| {
            self.layouts.contains_key(&note_block.block.id())
        };
        Some(LaidOutStretch {
            first: loaded.iter().position(is_laid_out)?,
            last: loaded.iter().rposition(is_laid_out)?,
            loaded: loaded.len(),
        })
    }

    fn lay_out_nearest_viewport(&mut self, amount: usize) -> usize {
        let (Some(state), Some(view), Some(mut stretch)) = (
            self.host_state.as_ref(),
            self.view.as_ref(),
            self.laid_out_stretch()
                .filter(|stretch| amount > 0 && stretch.blocks_left()),
        ) else {
            return 0;
        };
        let (mut above, mut below) = laid_out_reach(view);
        let environment = self.text_layout_environment(state);
        let loaded = self.library.loaded_blocks();
        let list_places = self.library.loaded_list_places();
        let mut laid_out = 0;
        while laid_out < amount {
            let upward = match (stretch.blocks_left_above(), stretch.blocks_left_below()) {
                (false, false) => break,
                (true, false) => true,
                (false, true) => false,
                (true, true) => above < below,
            };
            let index = if upward {
                stretch.first -= 1;
                stretch.first
            } else {
                stretch.last += 1;
                stretch.last
            };
            let note_block = &loaded[index];
            let layout = lay_out_block(
                &mut self.fonts,
                &note_block.block,
                list_places[index],
                environment,
            );
            let height = i64::from(layout.height());
            if upward {
                above += height;
            } else {
                below += height;
            }
            self.layouts.insert(note_block.block.id(), layout);
            laid_out += 1;
        }
        if laid_out > 0 {
            let run = self.laid_out_run();
            if let Some(view) = self.view.as_mut() {
                view.set_laid_out_run(run);
            }
        }
        laid_out
    }

    fn read_ahead(&mut self) {
        let (Some(view), Some(stretch)) = (self.view.as_ref(), self.laid_out_stretch()) else {
            return;
        };
        if self.library.is_loading_in_place() {
            return;
        }
        let viewport_height = view.viewport_height();
        let screens_above = self.scroll_speed.screens_ahead(viewport_height, false);
        let screens_below = self.scroll_speed.screens_ahead(viewport_height, true);
        let (above, below) = laid_out_reach(view);
        let wanted =
            |screens: u64| i64::try_from(u64::from(viewport_height) * screens).unwrap_or(i64::MAX);
        let blocks_per_screen = u64::from(self.blocks_per_screen());
        let count = |screens: u64| u32::try_from(blocks_per_screen * screens).unwrap_or(u32::MAX);
        if above < wanted(screens_above) && !stretch.blocks_left_above() {
            self.library
                .read_more(Direction::Backward, count(screens_above));
        }
        if below < wanted(screens_below) && !stretch.blocks_left_below() {
            self.library
                .read_more(Direction::Forward, count(screens_below));
        }
    }

    fn let_go_of_far_blocks(&mut self) {
        if self.library.is_loading_in_place() {
            return;
        }
        let (Some(view), Some(stretch)) = (self.view.as_ref(), self.laid_out_stretch()) else {
            return;
        };
        let kept = u64::from(view.viewport_height()) * SCREENS_KEPT_AROUND_VIEWPORT;
        let keep_from = view.viewport_offset().saturating_sub(kept);
        let keep_to = view.viewport_bottom() + kept;
        let read_ahead_reach = u64::from(view.viewport_height()) * MOST_SCREENS_READ_AHEAD;
        let placed = view.laid_out_blocks();
        let far_above = placed
            .windows(2)
            .take_while(|pair| {
                pair[0].bottom() <= keep_from
                    && pair[1].block_top + read_ahead_reach <= view.viewport_offset()
            })
            .count();
        let far_below = placed
            .windows(2)
            .rev()
            .take_while(|pair| {
                pair[1].block_top >= keep_to
                    && pair[0].bottom() >= view.viewport_bottom() + read_ahead_reach
            })
            .count();
        let with_those_not_laid_out = |far: usize, not_laid_out: usize| {
            if far == 0 { 0 } else { far + not_laid_out }
        };
        let drop_above = with_those_not_laid_out(far_above, stretch.first);
        let drop_below = with_those_not_laid_out(far_below, stretch.loaded - stretch.last - 1);
        if drop_above + drop_below == 0 {
            return;
        }
        let blocks: Vec<BlockId> = self
            .library
            .loaded_blocks()
            .iter()
            .map(|note_block| note_block.block.id())
            .collect();
        let kept = self.blocks_kept_loaded();
        let dropped_above = self.library.unload(Direction::Backward, drop_above, &kept);
        let dropped_below = self.library.unload(Direction::Forward, drop_below, &kept);
        let far_blocks = blocks[..dropped_above]
            .iter()
            .chain(&blocks[blocks.len() - dropped_below..]);
        for &block in far_blocks {
            self.layouts.remove(&block);
        }
        let run = self.laid_out_run();
        if let Some(view) = self.view.as_mut() {
            view.set_laid_out_run(run);
        }
    }
}

fn laid_out_reach(view: &NotebookView) -> (i64, i64) {
    let placed = view.laid_out_blocks();
    let difference = |from: u64, to: u64| {
        i64::try_from(from).unwrap_or(i64::MAX) - i64::try_from(to).unwrap_or(i64::MAX)
    };
    let above = placed.first().map_or(0, |first| {
        difference(view.viewport_offset(), first.block_top)
    });
    let below = placed
        .last()
        .map_or(0, |last| difference(last.bottom(), view.viewport_bottom()));
    (above, below)
}
