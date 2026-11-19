use super::NotebookApp;
use std::collections::hash_map::Entry;

use notebook_drawing::{ListNumbering, lay_out_block};
use text_layout::TextLayoutEnvironment;

use crate::block_layouts::LayingOut;
use crate::environment::text_layout_environment;
use host_contract::HostRequest;
use notebook_model::Selection;

impl NotebookApp {
    /// Takes in the replies that have come, waiting only for the read at launch, and lays out every loaded block.
    pub(super) fn bring_view_up_to_date(&mut self) {
        self.follow_storage(LayingOut::EveryLoadedBlock);
    }

    /// Waits for the reply to every request sent, then brings the view up to date, for a key or an edit that needs
    /// the blocks it asked for before it can act.
    pub(super) fn wait_for_storage(&mut self) {
        self.library.wait_for_replies();
        self.bring_view_up_to_date();
    }

    /// Takes in the replies that have come, waiting only for the read at launch, and places the blocks already laid
    /// out, laying out only blocks whose list number changed, and every loaded block while the view is not open.
    /// Says whether a reply brought blocks.
    pub(super) fn follow_storage(&mut self, laying_out: LayingOut) -> bool {
        if !self.library.launch_read_is_in() {
            self.library.wait_for_replies();
        }
        let brought_blocks = self.library.take_in_ready_replies();
        self.give_empty_library_its_first_note();
        let Some(state) = self.host_state else {
            return brought_blocks;
        };
        let laying_out = if self.view.is_none() {
            LayingOut::EveryLoadedBlock
        } else {
            laying_out
        };
        let environment = text_layout_environment(state, self.text_size);
        if self.far_read_has_come() {
            match (laying_out, self.layout_amount_left_in_frame) {
                (LayingOut::EveryLoadedBlock, _) => {
                    self.place_far_read(None);
                }
                (LayingOut::OnlyBlocksLaidOut, Some(amount)) => {
                    let laid_out = self.place_far_read(Some(amount));
                    self.layout_amount_left_in_frame = Some(amount.saturating_sub(laid_out));
                }
                (LayingOut::OnlyBlocksLaidOut, None) => return brought_blocks,
            }
        }
        self.lay_out_loaded_blocks(environment, laying_out);
        let run = self.laid_out_run();
        if let Some(view) = self.view.as_mut() {
            view.set_laid_out_run(run);
        } else {
            self.view = self.open_view(environment, run);
        }
        if self.selection.is_none() {
            self.selection = self
                .placing_caret()
                .and_then(|placing| placing.caret_at_launch())
                .map(Selection::caret);
            self.start_text_input();
        }
        brought_blocks
    }
}

impl NotebookApp {
    /// Lays out again each laid out block whose list number changed, and, for `EveryLoadedBlock`, every loaded
    /// block that is not laid out.
    pub(super) fn lay_out_loaded_blocks(
        &mut self,
        environment: TextLayoutEnvironment,
        laying_out: LayingOut,
    ) {
        let mut numbering = ListNumbering::default();
        for note_block in self.library.loaded_blocks() {
            let block = &note_block.block;
            let list_number = numbering.number(note_block.note, block);
            match self.layouts.entry(block.id()) {
                Entry::Occupied(laid_out) if laid_out.get().list_number() == list_number => {}
                Entry::Occupied(mut laid_out) => {
                    laid_out.insert(lay_out_block(&mut self.fonts, block, list_number, environment));
                }
                Entry::Vacant(vacant) if laying_out == LayingOut::EveryLoadedBlock => {
                    vacant.insert(lay_out_block(&mut self.fonts, block, list_number, environment));
                }
                Entry::Vacant(_) => {}
            }
        }
    }

    /// How much of the viewport's height the last frame drew as paper where blocks belong that were not laid out
    /// yet, because storage had not sent them or they were waiting to be laid out.
    ///
    /// A frame shows such paper only as an absence of glyphs, so this is how a script and the speed run see it.
    #[must_use]
    pub const fn drawn_paper_in_place_of_blocks(&self) -> u32 {
        self.drawn_paper_in_place_of_blocks
    }

    /// The app, laying out at most `amount` blocks that came from storage in one frame, in place of the app's own
    /// amount.
    ///
    /// A script that was written when every block read was laid out in the frame that read it keeps its literals
    /// with this.
    #[must_use]
    pub const fn with_blocks_laid_out_in_a_frame(mut self, amount: usize) -> Self {
        self.blocks_laid_out_in_a_frame = amount;
        self
    }

    pub(super) fn take_in_what_storage_sent(&mut self) {
        if self.library.take_in_ready_replies() {
            self.requests.push(HostRequest::Frame);
        }
    }

    pub(super) fn paper_in_place_of_blocks(&self) -> u32 {
        let Some(view) = self.view.as_ref() else {
            return 0;
        };
        let viewport_height = view.viewport_height();
        let loaded = self.library.loaded_blocks();
        let holds_blocks = self
            .library
            .notebook()
            .is_some_and(|notebook| notebook.notes.iter().any(|note| note.block_count > 0));
        let placed = view.laid_out_blocks();
        let (Some(first), Some(last)) = (placed.first(), placed.last()) else {
            return if holds_blocks { viewport_height } else { 0 };
        };
        let is_laid_out = |note_block: Option<&notebook_store::NoteBlock>| {
            note_block.is_some_and(|note_block| self.layouts.contains_key(&note_block.block.id()))
        };
        let blocks_above = !(self.library.reaches_start() && is_laid_out(loaded.first()));
        let blocks_below = !(self.library.reaches_end() && is_laid_out(loaded.last()));
        let above = if blocks_above {
            first.block_top.saturating_sub(view.viewport_offset())
        } else {
            0
        };
        let below = if blocks_below {
            view.viewport_bottom()
                .saturating_sub(last.block_top + u64::from(last.height))
        } else {
            0
        };
        u32::try_from((above + below).min(u64::from(viewport_height))).unwrap_or(viewport_height)
    }
}
