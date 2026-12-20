use host_contract::HostTime;
use notebook_editing::Patch;
use notebook_editor::Action;
use notebook_model::{NoteId, Selection, TextPosition};
use notebook_store::NotePart;

use super::NotebookShell;
use super::syncing::within_text;

#[derive(Clone, Copy, Debug)]
struct SelectionInNote {
    selection: Selection,
    note: Option<NoteId>,
}

/// Where the selection goes after Undo or Redo when the block it would go to is gone.
#[derive(Clone, Copy, Debug)]
pub struct PlaceLeft {
    note_of_step: Option<NoteId>,
    selection_before: Option<SelectionInNote>,
    removed_note_place: Option<usize>,
}

impl NotebookShell {
    pub(super) fn place_left_by(
        &self,
        patch: &Patch,
        note_of_step: Option<NoteId>,
        selection_before: Option<Selection>,
    ) -> PlaceLeft {
        let notes = self.library.notebook().map(|notebook| &notebook.notes);
        PlaceLeft {
            note_of_step,
            selection_before: selection_before.map(|selection| SelectionInNote {
                selection,
                note: self.note_of_selection_head(selection.head.block),
            }),
            removed_note_place: notes
                .zip(patch.remove_notes.first())
                .and_then(|(notes, removed)| notes.iter().position(|held| held.id == *removed)),
        }
    }

    pub(super) fn keep_selection_in_notes_left(&mut self, left: PlaceLeft, time: HostTime) {
        let Some(selection) = self.model.selection() else {
            return;
        };
        let of_step = SelectionInNote {
            selection,
            note: left.note_of_step,
        };
        let kept = self
            .selection_still_there(of_step)
            .or_else(|| self.selection_still_there(left.selection_before?))
            .or_else(|| self.caret_beside_note_removed(left.removed_note_place.unwrap_or(0)));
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
