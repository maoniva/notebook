use notebook_editing::{NoteDeletion, SelectionsOfDeletion, UndoOrRedo};
use notebook_model::{BlockId, ListNumbering, NoteId, NoteOrder, Time};
use notebook_store::{DeletedNote, NoteSummary, NoteToPut, StorageRequest};

use crate::awaited_answers::AwaitedAnswer;
use crate::note_order::index_in_order;
use crate::open_library::OpenLibrary;

impl OpenLibrary {
    /// Reads the open notebook's notes in Recently Deleted, waiting for storage, to be given by
    /// [`Self::deleted_notes`] from then on, and kept in step with every note deleted, restored or deleted for good
    /// after it. Its caller saves first, so that the file holds every note deleted before it.
    pub fn read_deleted_notes(&mut self) {
        let Some(notebook) = self.notebook.as_ref().map(|notebook| notebook.id) else {
            return;
        };
        self.send(
            StorageRequest::ReadDeletedNotes(notebook),
            AwaitedAnswer::DeletedNotes,
        );
        self.wait_for_replies();
    }

    /// The open notebook's notes in Recently Deleted, in the note order the person chose last, once
    /// [`Self::read_deleted_notes`] has read them; empty before.
    #[must_use]
    pub fn deleted_notes(&self) -> &[DeletedNote] {
        self.deleted_notes.as_deref().unwrap_or_default()
    }

    /// Moves `note` out of the open notebook at `time`: into Recently Deleted with its blocks as they are, or for good
    /// when it is blank, since a blank note holds nothing to bring back. A note moved into Recently Deleted is an undo
    /// step of its own, with the `selections` from before and after it. A blank note leaves no step, nor does one
    /// deleted with no selections, and the undo steps that change it go, as
    /// [`notebook_editing::UndoSteps::forget_note`] lets them go. The note leaves the notes and the loaded blocks. It
    /// is unsaved until a save is answered. Says whether the note was in the notebook.
    pub fn delete_note(
        &mut self,
        note: NoteId,
        selections: Option<SelectionsOfDeletion>,
        time: Time,
    ) -> bool {
        let Some(summary) = self.take_note_out(note) else {
            return false;
        };
        if summary.preview.is_none() {
            self.keep_blank_note_removed(note, time);
            self.forget_note(note);
            return true;
        }
        self.keep_note_deleted(&summary, time);
        if let Some(selections) = selections {
            self.undo_steps
                .record_note_deletion(NoteDeletion { note, selections });
            self.hold_note_deleted_by_latest_step(summary);
        } else {
            self.forget_note(note);
        }
        true
    }

    /// The deletion of a note that Undo takes back next, or that Redo makes again, when their next step is one.
    /// [`OpenLibrary::undo_note_deletion`] and [`OpenLibrary::redo_note_deletion`] make such a step.
    #[must_use]
    pub fn note_deletion_for(&self, undo_or_redo: UndoOrRedo) -> Option<NoteDeletion> {
        self.step_for(undo_or_redo)?.note_deletion
    }

    /// Undoes at `time` the deletion of a note, the latest undo step: the note comes back among the notes where the
    /// note order places it, as [`OpenLibrary::restore_note`] brings one back, with the dates it had. Redo can then
    /// delete it again. Says whether it came back.
    pub fn undo_note_deletion(&mut self, kept: Option<BlockId>, time: Time) -> bool {
        let Some(NoteDeletion { note, .. }) = self.note_deletion_for(UndoOrRedo::Undo) else {
            return false;
        };
        let Some(place) = (self.notes_deleted_by_steps.iter()).position(|held| held.id == note)
        else {
            return false;
        };
        let summary = self.notes_deleted_by_steps.remove(place);
        if let Some(deleted) = self.deleted_notes.as_mut() {
            deleted.retain(|deleted| deleted.summary.id != note);
        }
        self.bring_back(summary, kept, time);
        self.undo_steps.undone();
        true
    }

    /// Moves at `time` the note whose deletion was undone last to Recently Deleted again. Undo can then bring it back.
    /// Says whether the note was in the notebook.
    pub fn redo_note_deletion(&mut self, time: Time) -> bool {
        let Some(NoteDeletion { note, .. }) = self.note_deletion_for(UndoOrRedo::Redo) else {
            return false;
        };
        let Some(summary) = self.take_note_out(note) else {
            return false;
        };
        self.keep_note_deleted(&summary, time);
        self.undo_steps.redone();
        self.hold_note_deleted_by_latest_step(summary);
        true
    }

    fn bring_back(&mut self, summary: NoteSummary, kept: Option<BlockId>, time: Time) {
        let note = summary.id;
        self.put_note_in_order(summary);
        self.saving.keep_note_restored(note, time);
        self.keep_run_after_notes_moved(kept);
    }

    fn keep_note_deleted(&mut self, summary: &NoteSummary, time: Time) {
        let Some(notebook_id) = self.notebook.as_ref().map(|notebook| notebook.id) else {
            return;
        };
        self.saving.keep_note_put_outside(
            NoteToPut {
                id: summary.id,
                notebook: notebook_id,
                created: summary.created,
                modified: summary.modified,
                written: summary.written,
                deleted: Some(time),
            },
            time,
        );
        if let Some(deleted) = self.deleted_notes.as_mut() {
            insert_deleted_note_in_order(
                deleted,
                DeletedNote {
                    summary: summary.clone(),
                    deleted: time,
                },
                self.wanted_note_order,
            );
        }
    }

    pub(crate) fn put_deleted_notes_in_order(&mut self) {
        let note_order = self.wanted_note_order;
        if let Some(deleted) = self.deleted_notes.as_mut() {
            deleted.sort_by(|a, b| note_order.compare(&a.summary.dates(), &b.summary.dates()));
        }
    }

    fn hold_note_deleted_by_latest_step(&mut self, summary: NoteSummary) {
        self.notes_deleted_by_steps.push(summary);
        let steps = &self.undo_steps;
        self.notes_deleted_by_steps
            .retain(|held| steps.deletes_note(held.id));
    }

    /// Brings `note` back from Recently Deleted into the open notebook at `time`, among its notes where the note
    /// order places it, with its blocks as they were. The loaded blocks stay one run, beside `kept` when it is
    /// loaded. The undo step that deleted it goes, and every other stays. It is unsaved until a save is answered. Says
    /// whether the note was in Recently Deleted.
    pub fn restore_note(&mut self, note: NoteId, kept: Option<BlockId>, time: Time) -> bool {
        let Some(deleted) = self.deleted_notes.as_mut() else {
            return false;
        };
        let Some(place) = deleted
            .iter()
            .position(|deleted| deleted.summary.id == note)
        else {
            return false;
        };
        let restored = deleted.remove(place).summary;
        self.notes_deleted_by_steps.retain(|held| held.id != note);
        self.undo_steps.forget_note_deletion(note);
        self.bring_back(restored, kept, time);
        true
    }

    /// Deletes `notes` of Recently Deleted for good at `time`, with their blocks. The undo steps that can no
    /// longer be made go, as [`notebook_editing::UndoSteps::forget_notes`] lets them go. It is unsaved until a save is
    /// answered.
    pub fn delete_notes_for_good(&mut self, notes: &[NoteId], time: Time) {
        for &note in notes {
            self.saving.keep_note_removed(note, time);
        }
        if let Some(deleted) = self.deleted_notes.as_mut() {
            deleted.retain(|deleted| !notes.contains(&deleted.summary.id));
        }
        self.notes_deleted_by_steps
            .retain(|held| !notes.contains(&held.id));
        self.undo_steps
            .forget_notes(notes, &self.note_block_counts());
    }

    pub(crate) fn take_note_out(&mut self, note: NoteId) -> Option<NoteSummary> {
        let notebook = self.notebook.as_mut()?;
        let place = notebook
            .notes
            .iter()
            .position(|summary| summary.id == note)?;
        let summary = notebook.notes.remove(place);
        let (first, last) = (place == 0, place == notebook.notes.len());
        self.let_go_of_note_blocks(note, first, last);
        Some(summary)
    }

    fn keep_blank_note_removed(&mut self, note: NoteId, time: Time) {
        if !self.untouched_notes.let_go_of(note) {
            self.saving.keep_note_removed(note, time);
        }
    }

    pub(crate) fn forget_note(&mut self, note: NoteId) {
        self.undo_steps.forget_note(note, &self.note_block_counts());
    }

    fn let_go_of_note_blocks(&mut self, note: NoteId, first: bool, last: bool) {
        let Some(start) = self
            .loaded_blocks
            .iter()
            .position(|note_block| note_block.note == note)
        else {
            return;
        };
        let end = start
            + self.loaded_blocks[start..]
                .iter()
                .take_while(|note_block| note_block.note == note)
                .count();
        if start == 0 {
            self.reaches_start = first;
            self.list_numbering_before_loaded = ListNumbering::default();
        }
        if end == self.loaded_blocks.len() {
            self.reaches_end = last;
        }
        self.loaded_blocks.drain(start..end);
    }
}

pub fn insert_deleted_note_in_order(
    deleted_notes: &mut Vec<DeletedNote>,
    note: DeletedNote,
    note_order: NoteOrder,
) {
    let place = index_in_order(
        deleted_notes,
        |held| held.summary.dates(),
        &note.summary.dates(),
        note_order,
    );
    deleted_notes.insert(place, note);
}
