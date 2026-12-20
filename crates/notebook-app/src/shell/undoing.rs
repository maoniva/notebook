use host_contract::HostTime;
use notebook_editing::{NoteDeletion, SelectionInNote, UndoOrRedo};
use notebook_editor::Action;
use notebook_library::OpenLibrary;
use notebook_model::{BlockId, NoteId, Selection, TextPosition, Time};
use notebook_store::{Direction, NotePart};

use super::NotebookShell;
use super::selection_reading::within_text;

#[derive(Clone, Copy, Debug)]
struct CaretCandidates {
    of_step: SelectionInNote,
    note_brought_back: Option<NoteId>,
    before: Option<SelectionInNote>,
    removed_note_place: Option<usize>,
}

impl NotebookShell {
    fn caret_candidates(
        &self,
        of_step: SelectionInNote,
        removed_note: Option<NoteId>,
        selection_before: Option<Selection>,
    ) -> CaretCandidates {
        let notes = self.library.notebook().map(|notebook| &notebook.notes);
        CaretCandidates {
            of_step,
            note_brought_back: None,
            before: selection_before.map(|selection| self.with_its_notes(selection)),
            removed_note_place: notes
                .zip(removed_note)
                .and_then(|(notes, removed)| notes.iter().position(|held| held.id == removed)),
        }
    }

    pub(super) fn selection_in_note(&self) -> Option<SelectionInNote> {
        Some(self.with_its_notes(self.model.selection()?))
    }

    fn with_its_notes(&self, selection: Selection) -> SelectionInNote {
        SelectionInNote {
            selection,
            anchor_note: self.note_of_selection_head(selection.anchor.block),
            head_note: self.note_of_selection_head(selection.head.block),
        }
    }

    pub(super) fn undo_or_redo(
        &mut self,
        undo_or_redo: UndoOrRedo,
        selection_before: Option<Selection>,
        time: HostTime,
    ) {
        if let Some(deletion) = self.library.note_deletion_for(undo_or_redo) {
            self.undo_or_redo_note_deletion(deletion, undo_or_redo, selection_before, time);
            return;
        }
        let library = &self.library;
        let (patch, head_note, apply): (_, _, fn(&mut OpenLibrary, Time)) = match undo_or_redo {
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
        let of_step = SelectionInNote {
            selection: patch.selection,
            anchor_note: None,
            head_note,
        };
        let removed_note = patch.remove_notes.first().copied();
        let candidates = self.caret_candidates(of_step, removed_note, selection_before);
        self.apply_with_layout(&patch, apply);
        self.keep_selection_in_notes_held(candidates, time);
    }

    fn undo_or_redo_note_deletion(
        &mut self,
        deletion: NoteDeletion,
        undo_or_redo: UndoOrRedo,
        selection_before: Option<Selection>,
        time: HostTime,
    ) {
        let NoteDeletion {
            note,
            before,
            after,
        } = deletion;
        let wall_time = self.wall_time(time);
        let candidates = match undo_or_redo {
            UndoOrRedo::Undo => {
                let candidates = CaretCandidates {
                    note_brought_back: Some(note),
                    ..self.caret_candidates(before, None, selection_before)
                };
                let kept = self.block_kept_on_screen();
                if self.library.undo_note_deletion(kept, wall_time) {
                    self.put_note_in_view(note, time);
                    self.save(time);
                }
                candidates
            }
            UndoOrRedo::Redo => {
                let candidates = self.caret_candidates(after, Some(note), selection_before);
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
        let kept = self
            .selection_still_there(candidates.of_step)
            .or_else(|| self.caret_at_start_of(candidates.note_brought_back?))
            .or_else(|| self.selection_still_there(candidates.before?))
            .or_else(|| self.caret_beside_note_removed(candidates.removed_note_place.unwrap_or(0)));
        if let Some(kept) = kept.filter(|kept| *kept != selection) {
            self.apply_action(Action::SelectFromPlatform(kept), time);
            self.reveal(kept.head);
        }
    }

    fn is_loaded(&self, block: BlockId) -> bool {
        self.library.loaded_note_block(block).is_some()
    }

    fn selection_still_there(&mut self, place: SelectionInNote) -> Option<Selection> {
        let SelectionInNote {
            selection,
            anchor_note,
            head_note,
        } = place;
        let [head, anchor] = [selection.head.block, selection.anchor.block];
        let anchor_in_head_note = anchor_note.is_some() && anchor_note == head_note;
        if !self.is_loaded(head) || (anchor_in_head_note && !self.is_loaded(anchor)) {
            self.read_note_held(head_note?, NotePart::Whole)?;
        }
        if self.is_loaded(head)
            && !self.is_loaded(anchor)
            && let (Some(head_note), Some(anchor_note)) = (head_note, anchor_note)
        {
            self.read_on_from_note_to(head_note, anchor_note);
        }
        let within = |position: TextPosition| {
            let loaded = self.library.loaded_note_block(position.block)?;
            Some(within_text(position, loaded.block.text()))
        };
        let Some(head) = within(selection.head) else {
            let first = self.library.loaded_run().blocks_of(head_note?).next()?;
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
            return self.caret_at_start_of(notes.first()?.id);
        };
        Some(Selection::caret(caret))
    }

    fn caret_at_start_of(&mut self, note: NoteId) -> Option<Selection> {
        self.read_note_unless_loaded(note, NotePart::Whole)?;
        let first = self.library.loaded_run().blocks_of(note).next()?;
        let start = TextPosition::start_of(first.block.id());
        Some(Selection::caret(start))
    }

    fn read_on_from_note_to(&mut self, from: NoteId, to: NoteId) {
        let Some(notes) = self.library.notebook().map(|notebook| &notebook.notes) else {
            return;
        };
        let place_of = |note| notes.iter().position(|held| held.id == note);
        let (Some(from), Some(to)) = (place_of(from), place_of(to)) else {
            return;
        };
        let (direction, between) = if to < from {
            (Direction::Backward, to..=from)
        } else {
            (Direction::Forward, from..=to)
        };
        let count: u64 = notes[between].iter().map(|note| note.block_count).sum();
        self.wait_for_storage();
        self.library
            .read_more(direction, u32::try_from(count).unwrap_or(u32::MAX));
        self.take_in_read_note();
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
