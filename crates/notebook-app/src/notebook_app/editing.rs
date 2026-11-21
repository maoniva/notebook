use std::collections::HashMap;

use host_contract::{HostRequest, InputChanges, TextInputRequest};
use notebook_editing::{Edit, Patch, PlannedEdit, Refusal, StepJoining, plan_edit};
use notebook_editor::UnmovedChange;
use notebook_library::OpenLibrary;
use notebook_model::{BlockId, NoteId, Selection, Time};

use super::NotebookApp;
use crate::block_layouts::LayingOut;
use crate::environment::text_layout_environment;

impl NotebookApp {
    pub(super) fn report_own_change(&mut self, text: bool) {
        self.follow_selection_with_input_text();
        if self.text_input_started {
            self.requests
                .push(HostRequest::TextInput(TextInputRequest::Changed(
                    InputChanges {
                        text,
                        selection: true,
                        geometry: false,
                    },
                )));
        }
    }

    pub(super) fn apply_edit_joining(&mut self, edit: &Edit, joining: StepJoining) -> bool {
        let Some(selection) = self.model.selection() else {
            return false;
        };
        let Ok(planned) = self.planned_reading_what_it_needs(edit, selection) else {
            return false;
        };
        let patch = planned.patch.clone();
        self.apply_with_layout_and_selection(&patch, |library, time| {
            library.apply_edit(planned, joining, time);
        });
        true
    }

    fn planned_reading_what_it_needs(
        &mut self,
        edit: &Edit,
        selection: Selection,
    ) -> Result<PlannedEdit, Refusal> {
        let planned = plan_edit(edit, self.library.loaded_run(), selection);
        if planned != Err(Refusal::NeighbourNotLoaded) {
            return planned;
        }
        self.wait_for_storage();
        let notes: Vec<NoteId> = [selection.anchor.block, selection.head.block]
            .iter()
            .filter_map(|block| self.library.loaded_note_block(*block))
            .map(|note_block| note_block.note)
            .collect();
        if self.library.read_rest_of_notes(&notes) {
            self.wait_for_storage();
        }
        plan_edit(edit, self.library.loaded_run(), selection)
    }

    pub(super) fn apply_with_layout(
        &mut self,
        patch: &Patch,
        apply: impl FnOnce(&mut OpenLibrary, Time),
    ) {
        self.lay_out_patch(patch, apply);
        self.bring_view_up_to_date();
    }

    pub(super) fn apply_with_layout_and_selection(
        &mut self,
        patch: &Patch,
        apply: impl FnOnce(&mut OpenLibrary, Time),
    ) {
        self.lay_out_patch(patch, apply);
        self.apply_unmoved(UnmovedChange::SetSelection(patch.selection));
        self.bring_view_up_to_date();
    }

    fn lay_out_patch(&mut self, patch: &Patch, apply: impl FnOnce(&mut OpenLibrary, Time)) {
        let mut height_changes: HashMap<NoteId, i64> = HashMap::new();
        let mut changed_blocks = patch.remove.clone();
        changed_blocks.extend(patch.put.iter().map(|put| put.block.id()));
        let note_of: HashMap<BlockId, NoteId> = self
            .library
            .loaded_blocks()
            .iter()
            .map(|note_block| (note_block.block.id(), note_block.note))
            .collect();
        for block in &changed_blocks {
            if let (Some(note), Some(layout)) = (note_of.get(block), self.layouts.remove(block)) {
                *height_changes.entry(*note).or_default() -= i64::from(layout.height());
            }
        }
        let edit_time = self.wall_time(self.last_event_time);
        apply(&mut self.library, edit_time);
        self.ask_for_the_save_wake();
        if let Some(state) = self.host_state {
            self.lay_out_loaded_blocks(
                text_layout_environment(state, self.model.text_size()),
                LayingOut::EveryLoadedBlock,
            );
        }
        for put in &patch.put {
            if let Some(layout) = self.layouts.get(&put.block.id()) {
                *height_changes.entry(put.note).or_default() += i64::from(layout.height());
            }
        }
        let notes = self
            .library
            .notebook()
            .map(|notebook| notebook.notes.clone())
            .unwrap_or_default();
        let run = self.laid_out_run();
        if let Some(view) = self.view.as_mut() {
            for put_note in &patch.put_notes {
                if let Some(index) = notes.iter().position(|summary| summary.id == put_note.note) {
                    view.insert_note(index, put_note.note);
                }
            }
            for (note, height_change) in height_changes {
                if let Some(summary) = notes.iter().find(|summary| summary.id == note) {
                    view.change_note(note, summary.block_count, height_change);
                }
            }
            view.set_laid_out_run(run);
            for removed in &patch.remove_notes {
                view.remove_note(*removed);
            }
        }
    }

    pub(super) fn loaded_block(&self, block: BlockId) -> Option<&notebook_model::Block> {
        self.library
            .loaded_note_block(block)
            .map(|note_block| &note_block.block)
    }
}
