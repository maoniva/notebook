use notebook_model::{BlockId, NoteBlock, NoteId, NotebookId, Time};
use notebook_store::{NotePart, NoteRequest, NoteSummary, NoteToPut, StorageRequest};

use crate::awaited_answers::AwaitedAnswer;
use crate::note_order::index_in_order;
use crate::open_library::OpenLibrary;

/// A copy to make of a note of the open notebook.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NoteCopy {
    /// The note copied.
    pub of: NoteId,
    /// The notebook the copy goes to.
    pub to: NotebookId,
    /// The copy's id.
    pub copy: NoteId,
    /// The loaded block the loaded blocks stay one run beside, when the copy joins the open notebook.
    pub kept: Option<BlockId>,
}

impl OpenLibrary {
    /// Moves `note` out of the open notebook into the notebook `to` at `time`, with its blocks, its created, modified
    /// and written times and its saved heights as they are. It leaves the notes and the loaded blocks, and the undo
    /// steps that can no longer be made go, as [`notebook_editing::UndoSteps::forget_note`] lets them go. It is unsaved
    /// until a save is answered. An untouched note goes for good instead, as one the person leaves does, since `to` is
    /// kept in the library file alone. Says whether the note was in the notebook.
    pub fn move_note(&mut self, note: NoteId, to: NotebookId, time: Time) -> bool {
        let Some(summary) = self.take_note_out(note) else {
            return false;
        };
        if !self.untouched_notes.let_go_of(note) {
            self.saving
                .keep_note_put_outside(note_to_put(&summary, to), time);
            self.count_note_in(to);
        }
        self.forget_note(note);
        true
    }

    /// Makes the copy `note_copy` says at `time`, each block under the id `next_block_id` gives next: every block
    /// with its order key, kind, checked state, indent, text and spans as they are. The copy keeps `of`'s created and
    /// written times, is modified at `time` and has no saved height. In the open notebook it joins the notes where
    /// the note order places it, and the loaded blocks stay one run beside `kept`.
    ///
    /// It makes none of an untouched note, which holds nothing to copy.
    ///
    /// It reads the whole note, waiting for storage, so it does nothing while anything is unsaved: its caller saves
    /// first. The copy is unsaved until a save is answered. Says whether it was made.
    pub fn copy_note(
        &mut self,
        note_copy: NoteCopy,
        next_block_id: &mut dyn FnMut() -> BlockId,
        time: Time,
    ) -> bool {
        let NoteCopy { of, to, copy, kept } = note_copy;
        if self.saving.holds_unsaved_content() || self.note_is_untouched(of) {
            return false;
        }
        let Some(original) = self.notebook.as_ref().and_then(|notebook| {
            notebook
                .notes
                .iter()
                .find(|summary| summary.id == of)
                .cloned()
        }) else {
            return false;
        };
        let Some(blocks) = self.read_whole_note(of) else {
            return false;
        };
        let copied: Vec<NoteBlock> = blocks
            .into_iter()
            .map(|note_block| NoteBlock {
                note: copy,
                block: note_block.block.with_id(next_block_id()),
            })
            .collect();
        let summary = NoteSummary {
            id: copy,
            modified: time,
            height: None,
            ..original
        };
        self.saving.keep_blocks_put(&copied, time);
        if self.notebook.as_ref().is_some_and(|open| open.id == to) {
            self.put_note_in_order(summary);
            self.saving.keep_note_restored(copy, time);
            self.keep_run_after_notes_moved(kept);
        } else {
            self.saving
                .keep_note_put_outside(note_to_put(&summary, to), time);
            self.count_note_in(to);
        }
        true
    }

    pub(crate) fn put_note_in_order(&mut self, summary: NoteSummary) {
        let note_order = self.note_order;
        let Some(notebook) = self.notebook.as_mut() else {
            return;
        };
        let place = index_in_order(
            &notebook.notes,
            NoteSummary::dates,
            &summary.dates(),
            note_order,
        );
        notebook.notes.insert(place, summary);
    }

    fn read_whole_note(&mut self, note: NoteId) -> Option<Vec<NoteBlock>> {
        self.send(
            StorageRequest::ReadNote(NoteRequest {
                note,
                part: NotePart::Whole,
            }),
            AwaitedAnswer::WholeNote,
        );
        self.wait_for_replies();
        self.whole_note.take()
    }

    pub(crate) fn count_note_in(&mut self, notebook: NotebookId) {
        if let Some(listed) = self
            .notebooks
            .iter_mut()
            .find(|listed| listed.id == notebook)
        {
            listed.note_count += 1;
        }
    }
}

const fn note_to_put(summary: &NoteSummary, notebook: NotebookId) -> NoteToPut {
    NoteToPut {
        id: summary.id,
        notebook,
        created: summary.created,
        modified: summary.modified,
        written: summary.written,
        deleted: None,
    }
}
