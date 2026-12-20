use host_contract::HostTime;
use notebook_library::NoteCopy;
use notebook_model::{NoteId, NotebookId};

use super::NotebookShell;

impl NotebookShell {
    pub(super) fn move_note(&mut self, note: NoteId, to: NotebookId, time: HostTime) {
        self.take_note_out(note, time, |shell, wall_time| {
            shell.library.move_note(note, to, wall_time)
        });
    }

    pub(super) fn copy_note(&mut self, note: NoteId, to: NotebookId, time: HostTime) {
        if self.make_copy(note, to, time).is_some() {
            self.after_notes_changed(time);
        }
    }

    pub(super) fn duplicate_note(&mut self, note: NoteId, time: HostTime) {
        let Some(here) = self.library.notebook().map(|notebook| notebook.id) else {
            return;
        };
        let Some(copy) = self.make_copy(note, here, time) else {
            return;
        };
        self.save(time);
        self.show_note_joined(copy, time);
        self.after_notes_changed(time);
    }

    fn make_copy(&mut self, note: NoteId, to: NotebookId, time: HostTime) -> Option<NoteId> {
        self.save(time);
        let wall_time = self.wall_time(time);
        let kept = self.block_kept_on_screen();
        let copy = self.new_ids.note_id(wall_time);
        let new_ids = &mut self.new_ids;
        let mut next_block_id = || new_ids.block_id(wall_time);
        let note_copy = NoteCopy {
            of: note,
            to,
            copy,
            kept,
        };
        self.library
            .copy_note(note_copy, &mut next_block_id, wall_time)
            .then_some(copy)
    }
}
