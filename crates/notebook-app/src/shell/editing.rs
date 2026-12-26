use std::collections::HashMap;

use host_contract::{HostRequest, InputChanges, TextInputRequest};
use notebook_drawing::BlockLayout;
use notebook_editing::Patch;
use notebook_library::OpenLibrary;
use notebook_model::{BlockId, NoteBlock, NoteId, Time};

use super::NotebookShell;
use crate::block_layouts::LayingOut;

pub(super) struct ChangeToLayOut<'a> {
    pub put: &'a [NoteBlock],
    pub remove: &'a [BlockId],
    pub put_notes: &'a [NoteId],
    pub remove_notes: &'a [NoteId],
    pub changed_notes: &'a [NoteId],
}

struct HeightInNote {
    note: NoteId,
    height: u32,
}

impl NotebookShell {
    pub(super) fn report_own_change(&mut self, text: bool) {
        let stretch_before = self.input_stretch;
        self.follow_selection_with_input_text();
        if self.text_input_started {
            self.requests
                .push(HostRequest::TextInput(TextInputRequest::Changed(
                    InputChanges {
                        text: text || self.input_stretch != stretch_before,
                        selection: true,
                        geometry: false,
                    },
                )));
        }
    }

    pub(super) fn apply_with_layout(
        &mut self,
        patch: &Patch,
        apply: impl FnOnce(&mut OpenLibrary, Time),
    ) {
        self.lay_out_patch(patch, apply);
        self.bring_view_up_to_date();
    }

    fn lay_out_patch(&mut self, patch: &Patch, apply: impl FnOnce(&mut OpenLibrary, Time)) {
        let put_notes: Vec<NoteId> = patch.put_notes.iter().map(|put| put.note).collect();
        let change = ChangeToLayOut {
            put: &patch.put,
            remove: &patch.remove,
            put_notes: &put_notes,
            remove_notes: &patch.remove_notes,
            changed_notes: &[],
        };
        self.lay_out_change(&change, apply);
    }

    pub(super) fn lay_out_change(
        &mut self,
        change: &ChangeToLayOut<'_>,
        apply: impl FnOnce(&mut OpenLibrary, Time),
    ) {
        self.carry_misspelled_words_over(change.put);
        self.note_texts_about_to_change(change);
        self.lay_out_loaded_blocks_missing_from_the_laid_out_run();
        let mut height_changes: HashMap<NoteId, i64> =
            change.changed_notes.iter().map(|note| (*note, 0)).collect();
        let changed_blocks_before = self.take_heights_of_changed_blocks(change);
        for before in changed_blocks_before.values() {
            *height_changes.entry(before.note).or_default() -= i64::from(before.height);
        }
        let edit_time = self.wall_time(self.last_event_time);
        apply(&mut self.library, edit_time);
        self.follow_text_under_spelling_menu();
        self.ask_for_the_save_wake();
        if let Some(state) = &self.host_state {
            let kept_layouts_height_changes = self.lay_out_loaded_blocks(
                self.text_layout_environment(state),
                LayingOut::EveryLoadedBlock,
            );
            for (note, height_change) in kept_layouts_height_changes {
                *height_changes.entry(note).or_default() += height_change;
            }
        }
        for put in change.put {
            let block = put.block.id();
            let height_now = self.layouts.get(&block).map(BlockLayout::height);
            let height_before = changed_blocks_before
                .get(&block)
                .map(|before| before.height);
            if let Some(height) = height_now.or(height_before) {
                *height_changes.entry(put.note).or_default() += i64::from(height);
            }
        }
        let run = self.laid_out_run();
        let notes = self
            .library
            .notebook()
            .map_or(&[][..], |notebook| notebook.notes.as_slice());
        if let Some(view) = self.view.as_mut() {
            for put_note in change.put_notes {
                if let Some(index) = notes.iter().position(|summary| summary.id == *put_note) {
                    view.insert_note(view_index_after(view, &notes[..index]), *put_note);
                    if let Some(note_list) = self.sidebars.note_list.as_mut() {
                        note_list.glide_in(*put_note, self.last_event_time);
                    }
                }
            }
            for (note, height_change) in height_changes {
                if let Some(summary) = notes.iter().find(|summary| summary.id == note) {
                    view.change_note(note, summary.block_count, height_change);
                }
            }
            view.set_laid_out_run(run);
            for removed in change.remove_notes {
                view.remove_note(*removed);
            }
        }
    }

    fn take_heights_of_changed_blocks(
        &mut self,
        change: &ChangeToLayOut<'_>,
    ) -> HashMap<BlockId, HeightInNote> {
        let note_of: HashMap<BlockId, NoteId> = self
            .library
            .loaded_blocks()
            .iter()
            .map(|note_block| (note_block.block.id(), note_block.note))
            .collect();
        let put = change.put.iter().map(|put| put.block.id());
        let changed_blocks = change.remove.iter().copied().chain(put);
        changed_blocks
            .filter_map(|block| {
                let height = self.layouts.remove(&block)?.height();
                let note = *note_of.get(&block)?;
                Some((block, HeightInNote { note, height }))
            })
            .collect()
    }

    pub(super) fn loaded_block(&self, block: BlockId) -> Option<&notebook_model::Block> {
        self.library
            .loaded_note_block(block)
            .map(|note_block| &note_block.block)
    }
}

fn view_index_after(
    view: &notebook_view::NotebookView,
    before: &[notebook_store::NoteSummary],
) -> usize {
    before
        .iter()
        .rev()
        .find_map(|summary| view.notes().iter().position(|entry| entry.id == summary.id))
        .map_or(0, |held| held + 1)
}
