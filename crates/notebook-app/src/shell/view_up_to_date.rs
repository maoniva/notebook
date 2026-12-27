use super::NotebookShell;
use std::collections::hash_map::Entry;

use notebook_drawing::{TextLayoutEnvironment, lay_out_block};
use notebook_model::NoteId;

use crate::block_layouts::LayingOut;
use host_contract::HostRequest;
use notebook_editor::Action;

const LAY_OUT_RUN: &str = "lay_out_run";

impl NotebookShell {
    pub(super) fn bring_view_up_to_date(&mut self) {
        self.follow_storage(LayingOut::EveryLoadedBlock);
    }

    pub(super) fn wait_for_storage(&mut self) {
        self.library.wait_for_replies();
        self.bring_view_up_to_date();
    }

    pub(super) fn follow_storage(&mut self, laying_out: LayingOut) -> bool {
        if !self.library.launch_read_is_in() {
            self.library.wait_for_replies();
        }
        let brought_blocks = self.library.take_in_ready_replies();
        self.follow_written_save();
        self.give_empty_library_its_first_note();
        if self.host_state.is_some() && self.view.is_none() {
            self.lay_out_with_settings_of_notebook_shown();
        }
        let Some(state) = &self.host_state else {
            return brought_blocks;
        };
        let laying_out = if self.view.is_none() {
            LayingOut::EveryLoadedBlock
        } else {
            laying_out
        };
        let environment = self.text_layout_environment(state);
        if laying_out == LayingOut::EveryLoadedBlock {
            self.lay_out_run_of_every_loaded_block(environment);
        } else {
            if self.far_read_has_come() {
                let Some(amount) = self.layout_amount_left_in_frame else {
                    return brought_blocks;
                };
                let laid_out = self.place_far_read(Some(amount));
                self.layout_amount_left_in_frame = Some(amount.saturating_sub(laid_out));
            }
            if !self.view_holds_the_loaded_blocks() {
                self.lay_out_run(environment, LayingOut::OnlyBlocksLaidOut);
            }
        }
        if self.model.text_selection().is_none() {
            self.open_at_a_new_note_after_launch();
        }
        if self.model.text_selection().is_none() {
            let caret = self
                .placing_caret()
                .and_then(|placing| placing.caret_at_launch());
            if let Some(caret) = caret {
                self.apply_action(Action::PlaceCaretAtLaunch(caret), self.last_event_time);
            }
            self.start_text_input();
        }
        if brought_blocks {
            self.follow_moved_notes();
        }
        brought_blocks
    }
}

impl NotebookShell {
    fn lay_out_with_settings_of_notebook_shown(&mut self) {
        let environment_before = self.text_layout_environment_now();
        self.take_settings_of_notebook_shown();
        if self.text_layout_environment_now() != environment_before {
            self.layouts.clear();
            self.note_text_column_laid_out_now();
        }
    }

    fn view_holds_the_loaded_blocks(&self) -> bool {
        self.loaded_blocks_revision_of_laid_out_run == Some(self.library.loaded_blocks_revision())
    }

    pub(super) fn lay_out_loaded_blocks_missing_from_the_laid_out_run(&mut self) {
        let Some(state) = &self.host_state else {
            return;
        };
        let Some(view) = &self.view else {
            return;
        };
        let laid_out_run_holds_every_loaded_block = self.view_holds_the_loaded_blocks()
            && view.laid_out_blocks().len() == self.library.loaded_blocks().len();
        if laid_out_run_holds_every_loaded_block {
            return;
        }
        self.lay_out_run_of_every_loaded_block(self.text_layout_environment(state));
    }

    fn lay_out_run_of_every_loaded_block(&mut self, environment: TextLayoutEnvironment) {
        if self.far_read_has_come() {
            self.place_far_read(None);
        }
        self.lay_out_run(environment, LayingOut::EveryLoadedBlock);
    }

    fn lay_out_run(&mut self, environment: TextLayoutEnvironment, laying_out: LayingOut) {
        part_timing::time_step(LAY_OUT_RUN, || {
            self.lay_out_loaded_blocks(environment, laying_out);
            let run = self.laid_out_run();
            if let Some(view) = self.view.as_mut() {
                view.set_laid_out_run(run);
            } else {
                self.view = self.open_view(environment, run);
                self.note_current_notebook();
            }
            self.loaded_blocks_revision_of_laid_out_run =
                Some(self.library.loaded_blocks_revision());
        });
    }

    pub(super) fn lay_out_loaded_blocks(
        &mut self,
        environment: TextLayoutEnvironment,
        laying_out: LayingOut,
    ) -> Vec<(NoteId, i64)> {
        let mut height_changes = Vec::new();
        let list_places = self.library.loaded_list_places();
        for (note_block, list_place) in self.library.loaded_blocks().iter().zip(list_places) {
            let block = &note_block.block;
            let entry = self.layouts.entry(block.id());
            let height_before = match &entry {
                Entry::Occupied(laid_out) if laid_out.get().list_place() == list_place => continue,
                Entry::Occupied(laid_out) => Some(laid_out.get().height()),
                Entry::Vacant(_) => None,
            };
            let layout = match entry {
                Entry::Occupied(laid_out)
                    if laid_out.get().list_place().number == list_place.number =>
                {
                    let layout = laid_out.into_mut();
                    layout.set_item_follows(list_place.item_follows);
                    layout
                }
                Entry::Vacant(_) if laying_out == LayingOut::OnlyBlocksLaidOut => continue,
                entry => entry
                    .insert_entry(lay_out_block(
                        &mut self.fonts,
                        block,
                        list_place,
                        environment,
                    ))
                    .into_mut(),
            };
            if let Some(height_before) = height_before
                && layout.height() != height_before
            {
                let height_change = i64::from(layout.height()) - i64::from(height_before);
                height_changes.push((note_block.note, height_change));
            }
        }
        height_changes
    }

    /// How much of the viewport's height the last frame drew as paper where blocks belong that were not laid out
    /// yet, because storage had not sent them or they were waiting to be laid out.
    ///
    /// A frame shows such paper only as an absence of glyphs, so this is how a script and the speed run see it.
    #[must_use]
    pub const fn drawn_paper_in_place_of_blocks(&self) -> u32 {
        self.last_frame.paper_in_place_of_blocks
    }

    /// Lays out at most `amount` blocks that came from storage in one frame, in place of the app's own
    /// amount.
    ///
    /// A script that was written when every block read was laid out in the frame that read it keeps its literals
    /// with this.
    pub const fn with_blocks_laid_out_in_a_frame(&mut self, amount: usize) {
        self.blocks_laid_out_in_a_frame = amount;
    }

    pub(super) fn take_in_what_storage_sent(&mut self) {
        if self.library.take_in_ready_replies() {
            self.requests.push(HostRequest::Frame);
        }
        self.take_in_what_the_engine_sent();
        self.take_in_search_answer();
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
            view.viewport_bottom().saturating_sub(last.bottom())
        } else {
            0
        };
        u32::try_from((above + below).min(u64::from(viewport_height))).unwrap_or(viewport_height)
    }
}
