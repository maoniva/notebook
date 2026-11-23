use notebook_model::{BlockId, ListNumbering, NoteId, Time};
use notebook_store::{DeletedNote, NoteToPut, StorageRequest};

use crate::open_library::{AwaitedAnswer, OpenLibrary};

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

    /// The open notebook's notes in Recently Deleted, the one deleted longest ago first, once
    /// [`Self::read_deleted_notes`] has read them; empty before.
    #[must_use]
    pub fn deleted_notes(&self) -> &[DeletedNote] {
        self.deleted_notes.as_deref().unwrap_or_default()
    }

    /// Moves `note` out of the open notebook at `time`: into Recently Deleted with its blocks as they are, or for
    /// good when it is blank, since a blank note holds nothing to bring back. It leaves the notes and the loaded
    /// blocks, and the undo steps that change it go, as [`notebook_editing::UndoSteps::forget_note`] lets them go.
    /// It is unsaved until a save is answered. Says whether the note was in the notebook.
    pub fn delete_note(&mut self, note: NoteId, time: Time) -> bool {
        let Some(notebook) = self.notebook.as_mut() else {
            return false;
        };
        let Some(place) = notebook.notes.iter().position(|summary| summary.id == note) else {
            return false;
        };
        let summary = notebook.notes.remove(place);
        let notebook_id = notebook.id;
        let (first, last) = (place == 0, place == notebook.notes.len());
        self.let_go_of_note_blocks(note, (first, last));
        self.undo_steps.forget_note(note);
        if summary.preview.is_none() {
            self.saving.note_note_removed(note, time);
            return true;
        }
        self.saving.note_note_deleted(
            NoteToPut {
                id: note,
                notebook: notebook_id,
                created: summary.created,
                modified: summary.modified,
                written: summary.written,
                deleted: Some(time),
            },
            time,
        );
        if let Some(deleted) = self.deleted_notes.as_mut() {
            deleted.push(DeletedNote {
                summary,
                deleted: time,
            });
        }
        true
    }

    /// Brings `note` back from Recently Deleted into the open notebook at `time`, among its notes where the note
    /// order places it, with its blocks as they were. The loaded blocks stay one run, beside `kept` when it is
    /// loaded. It is unsaved until a save is answered. Says whether the note was in Recently Deleted.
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
        let note_order = self.note_order;
        let Some(notebook) = self.notebook.as_mut() else {
            return false;
        };
        let place = notebook.notes.partition_point(|summary| {
            note_order
                .compare(&summary.dates(), &restored.dates())
                .is_lt()
        });
        notebook.notes.insert(place, restored);
        self.saving.note_note_restored(note, time);
        self.keep_run_after_notes_moved(kept);
        true
    }

    /// Deletes `notes` of Recently Deleted for good at `time`, with their blocks. It is unsaved until a save is
    /// answered.
    pub fn delete_notes_for_good(&mut self, notes: &[NoteId], time: Time) {
        for &note in notes {
            self.saving.note_note_removed(note, time);
        }
        if let Some(deleted) = self.deleted_notes.as_mut() {
            deleted.retain(|deleted| !notes.contains(&deleted.summary.id));
        }
    }

    fn let_go_of_note_blocks(&mut self, note: NoteId, (first, last): (bool, bool)) {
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
