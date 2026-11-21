use std::collections::HashMap;

use host_contract::{HostRequest, HostTime, InputChanges, TextInputRequest};
use notebook_editing::{Edit, Patch, PlannedEdit, Refusal, StepJoining, plan_edit};
use notebook_editor::{TypedPiece, UnmovedChange};
use notebook_library::OpenLibrary;
use notebook_model::{BlockId, NoteId, Selection, TextPosition, Time};

use super::NotebookApp;
use crate::block_layouts::LayingOut;
use crate::environment::text_layout_environment;

impl NotebookApp {
    pub(super) fn type_pieces(&mut self, pieces: &[TypedPiece]) -> bool {
        let mut edited = false;
        for piece in pieces {
            let Some(selection) = self.model.selection() else {
                break;
            };
            let applied = match piece {
                TypedPiece::Text(text) => self.replace_selection(selection, text),
                TypedPiece::LineBreak => {
                    if !selection.is_caret() {
                        self.replace_selection(selection, "");
                    }
                    self.split_at_caret()
                }
            };
            edited |= applied;
            if !applied {
                break;
            }
        }
        edited
    }

    pub(super) fn show_selection_moved(&mut self, time: HostTime, text_changed: bool) {
        self.caret_blink.restart(time);
        if let Some(selection) = self.model.selection() {
            self.reveal(selection.head);
        }
        self.requests.push(HostRequest::Frame);
        self.report_own_change(text_changed);
    }

    pub(super) fn report_own_change(&mut self, text: bool) {
        if let Some(view) = self.view.as_mut() {
            view.give_up_margins_that_move_nothing();
        }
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

    pub(super) fn select_from_to(&mut self, start: TextPosition, end: TextPosition) {
        let backward = Selection {
            anchor: end,
            head: start,
        };
        if self.model.selection() != Some(backward) {
            self.apply_unmoved(UnmovedChange::SetSelection(Selection {
                anchor: start,
                head: end,
            }));
        }
    }

    pub(super) fn apply_edit(&mut self, edit: &Edit) -> bool {
        self.apply_edit_joining(edit, StepJoining::Typing)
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

    fn replace_selection(&mut self, selection: Selection, text: &str) -> bool {
        let place = |position: TextPosition| {
            self.library
                .place_of(position.block)
                .map(|place| (place, position.text_offset))
        };
        let (start, end) = if place(selection.anchor) <= place(selection.head) {
            (selection.anchor, selection.head)
        } else {
            (selection.head, selection.anchor)
        };
        if selection.is_caret() && text.is_empty() {
            return true;
        }
        let Some(block) = self.loaded_block(start.block) else {
            return false;
        };
        let formats = self
            .model
            .typing_formats_at(selection, block, start.text_offset);
        let edit = if start.block == end.block {
            Edit::ReplaceText {
                block: start.block,
                start: start.text_offset,
                end: end.text_offset,
                text: text.to_owned(),
                formats,
            }
        } else {
            Edit::ReplaceAcross {
                start,
                end,
                text: text.to_owned(),
                formats,
            }
        };
        let applied = self.apply_edit(&edit);
        self.apply_unmoved(UnmovedChange::KeepTypingFormatAt(selection));
        applied
    }

    fn split_at_caret(&mut self) -> bool {
        let Some(caret) = self
            .model
            .selection()
            .and_then(|selection| selection.caret_position())
        else {
            return false;
        };
        let new_block = self.new_block_id();
        self.apply_edit(&Edit::SplitBlock {
            at: caret,
            new_block,
        })
    }

    pub(super) fn new_block_id(&mut self) -> BlockId {
        self.new_ids.block_id(self.wall_time(self.last_event_time))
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
                view.hold_note_view_margins(note);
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
