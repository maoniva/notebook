use notebook_model::{BlockId, NoteBlock, NoteId, NotebookId, Time};
use notebook_store::{NotePart, NoteRequest, NoteSummary, NoteToPut, StorageRequest};

use crate::open_library::{AwaitedAnswer, OpenLibrary};

impl OpenLibrary {
    /// Moves `note` out of the open notebook into the notebook `to` at `time`, with its blocks, its created, modified
    /// and written times and its saved heights as they are. It leaves the notes and the loaded blocks, and the undo
    /// steps that change it go. It is unsaved until a save is answered. Says whether the note was in the notebook.
    pub fn move_note(&mut self, note: NoteId, to: NotebookId, time: Time) -> bool {
        let Some(summary) = self.take_note_out(note) else {
            return false;
        };
        self.saving
            .note_note_put_outside(note_to_put(&summary, to), time);
        self.count_note_in(to);
        true
    }

    /// Makes a note like `of`, a note of the open notebook, in the notebook `to` at `time`, as the note `copy`, each block under the id `next_block_id` gives next: every block
    /// with its order key, kind, checked state, indent, text and spans as they are. The copy keeps `of`'s created and
    /// written times, is modified at `time` and has no saved height. In the open notebook it joins the notes where
    /// the note order places it, and the loaded blocks stay one run beside `kept`.
    ///
    /// It reads the whole note, waiting for storage, so it does nothing while anything is unsaved: its caller saves
    /// first. The copy is unsaved until a save is answered. Says whether it was made.
    pub fn copy_note(
        &mut self,
        (of, to): (NoteId, NotebookId),
        (copy, next_block_id): (NoteId, &mut dyn FnMut() -> BlockId),
        (kept, time): (Option<BlockId>, Time),
    ) -> bool {
        if self.saving.holds_unsaved_content() {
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
        self.saving.note_blocks_copied(&copied, time);
        if self.notebook.as_ref().is_some_and(|open| open.id == to) {
            self.put_note_in_order(summary);
            self.saving.note_note_restored(copy, time);
            self.keep_run_after_notes_moved(kept);
        } else {
            self.saving
                .note_note_put_outside(note_to_put(&summary, to), time);
            self.count_note_in(to);
        }
        true
    }

    pub(crate) fn put_note_in_order(&mut self, summary: NoteSummary) {
        let note_order = self.note_order;
        let Some(notebook) = self.notebook.as_mut() else {
            return;
        };
        let place = notebook
            .notes
            .partition_point(|held| note_order.compare(&held.dates(), &summary.dates()).is_lt());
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

    fn count_note_in(&mut self, notebook: NotebookId) {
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
