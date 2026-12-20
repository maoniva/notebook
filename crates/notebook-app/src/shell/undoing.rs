use host_contract::HostTime;
use notebook_editing::{SelectionInNote, UndoOrRedo};
use notebook_editor::Action;
use notebook_library::OpenLibrary;
use notebook_model::{NoteId, Selection, TextPosition, Time};
use notebook_store::NotePart;

use super::NotebookShell;
use super::selection_reading::within_text;

#[derive(Clone, Copy, Debug)]
struct CaretCandidates {
    note_of_step: Option<NoteId>,
    selection_before: Option<SelectionInNote>,
    removed_note_place: Option<usize>,
}

impl NotebookShell {
    fn caret_candidates(
        &self,
        removed_note: Option<NoteId>,
        note_of_step: Option<NoteId>,
        selection_before: Option<Selection>,
    ) -> CaretCandidates {
        let notes = self.library.notebook().map(|notebook| &notebook.notes);
        CaretCandidates {
            note_of_step,
            selection_before: selection_before.map(|selection| self.in_note(selection)),
            removed_note_place: notes
                .zip(removed_note)
                .and_then(|(notes, removed)| notes.iter().position(|held| held.id == removed)),
        }
    }

    pub(super) fn in_note(&self, selection: Selection) -> SelectionInNote {
        SelectionInNote {
            selection,
            note: self.note_of_selection_head(selection.head.block),
        }
    }

    pub(super) fn undo_or_redo(
        &mut self,
        undo_or_redo: UndoOrRedo,
        selection_before: Option<Selection>,
        time: HostTime,
    ) {
        if let Some(note) = self.library.note_deletion_for(undo_or_redo) {
            self.undo_or_redo_note_deletion(note, undo_or_redo, selection_before, time);
            return;
        }
        let library = &self.library;
        let (patch, note_of_step, apply): (_, _, fn(&mut OpenLibrary, Time)) = match undo_or_redo {
            UndoOrRedo::Undo => (
                library.patch_to_undo(),
                library.note_selected_by_undo(),
                OpenLibrary::undo,
            ),
            UndoOrRedo::Redo => (
                library.patch_to_redo(),
                library.note_selected_by_redo(),
                OpenLibrary::redo,
            ),
        };
        let Some(patch) = patch.cloned() else {
            return;
        };
        let candidates = self.caret_candidates(
            patch.remove_notes.first().copied(),
            note_of_step,
            selection_before,
        );
        self.apply_with_layout(&patch, apply);
        self.keep_selection_in_notes_held(candidates, time);
    }

    fn undo_or_redo_note_deletion(
        &mut self,
        note: NoteId,
        undo_or_redo: UndoOrRedo,
        selection_before: Option<Selection>,
        time: HostTime,
    ) {
        let wall_time = self.wall_time(time);
        let candidates = match undo_or_redo {
            UndoOrRedo::Undo => {
                let note_of_step = self.library.note_selected_by_undo();
                let candidates = self.caret_candidates(None, note_of_step, selection_before);
                let kept = self.block_kept_on_screen();
                if self.library.undo_note_deletion(kept, wall_time) {
                    self.view_note_joined(note, time);
                }
                candidates
            }
            UndoOrRedo::Redo => {
                let note_of_step = self.library.note_selected_by_redo();
                let candidates = self.caret_candidates(Some(note), note_of_step, selection_before);
                let neighbour = self.neighbour_of(note);
                if self.library.redo_note_deletion(wall_time) {
                    self.follow_note_taken_out(note, neighbour, time);
                }
                candidates
            }
        };
        self.keep_selection_in_notes_held(candidates, time);
        self.after_notes_changed(time);
    }

    fn keep_selection_in_notes_held(&mut self, candidates: CaretCandidates, time: HostTime) {
        let Some(selection) = self.model.selection() else {
            return;
        };
        let of_step = SelectionInNote {
            selection,
            note: candidates.note_of_step,
        };
        let kept = self
            .selection_still_there(of_step)
            .or_else(|| self.selection_still_there(candidates.selection_before?))
            .or_else(|| self.caret_beside_note_removed(candidates.removed_note_place.unwrap_or(0)));
        if let Some(kept) = kept.filter(|kept| *kept != selection) {
            self.apply_action(Action::SelectFromPlatform(kept), time);
            self.reveal(kept.head);
        }
    }

    fn selection_still_there(&mut self, place: SelectionInNote) -> Option<Selection> {
        let SelectionInNote { selection, note } = place;
        let head = selection.head.block;
        if self.library.loaded_note_block(head).is_none() {
            self.read_note_held(note?, NotePart::Whole)?;
        }
        let within = |position: TextPosition| {
            let loaded = self.library.loaded_note_block(position.block)?;
            Some(within_text(position, loaded.block.text()))
        };
        let Some(head) = within(selection.head) else {
            let first = self.library.loaded_run().blocks_of(note?).next()?;
            return Some(Selection::caret(TextPosition::start_of(first.block.id())));
        };
        Some(Selection {
            anchor: within(selection.anchor).unwrap_or(head),
            head,
        })
    }

    fn caret_beside_note_removed(&mut self, removed: usize) -> Option<Selection> {
        let notes = &self.library.notebook()?.notes;
        let note_before = removed.checked_sub(1).and_then(|before| notes.get(before));
        let caret = if let Some(before) = note_before.map(|note| note.id) {
            let count = self.blocks_per_screen();
            self.read_note_unless_loaded(before, NotePart::Last(count))?;
            let last = self.library.loaded_run().blocks_of(before).next_back()?;
            TextPosition::end_of(&last.block)
        } else {
            let first = notes.first()?.id;
            self.read_note_unless_loaded(first, NotePart::Whole)?;
            let first = self.library.loaded_run().blocks_of(first).next()?;
            TextPosition::start_of(first.block.id())
        };
        Some(Selection::caret(caret))
    }

    fn read_note_unless_loaded(&mut self, note: NoteId, part: NotePart) -> Option<()> {
        if self.library.loaded_run().blocks_of(note).next().is_some() {
            return Some(());
        }
        self.read_note_held(note, part)
    }

    fn read_note_held(&mut self, note: NoteId, part: NotePart) -> Option<()> {
        let notes = &self.library.notebook()?.notes;
        if !notes.iter().any(|held| held.id == note) {
            return None;
        }
        self.take_in_note(note, part);
        self.bring_view_up_to_date();
        Some(())
    }
}
