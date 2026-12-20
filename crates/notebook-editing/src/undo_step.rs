use icu_segmenter::GraphemeClusterSegmenter;
use notebook_model::{BlockId, NoteId, Selection};

use crate::Patch;
use crate::edit::changes_nothing;

/// Whether a step is undone, or made again once it was undone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UndoOrRedo {
    /// The latest undo step is undone.
    Undo,
    /// The step undone last is made again.
    Redo,
}

impl UndoOrRedo {
    /// Redo for Undo, and Undo for Redo.
    #[must_use]
    pub const fn reversed(self) -> Self {
        match self {
            Self::Undo => Self::Redo,
            Self::Redo => Self::Undo,
        }
    }
}

/// A note moved to Recently Deleted as an undo step, with its blocks left as they are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NoteDeletion {
    /// The note.
    pub note: NoteId,
    /// The selections the step puts back.
    pub selections: SelectionsOfDeletion,
}

/// The selections an undo step that deletes a note puts back, by Undo and by Redo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SelectionsOfDeletion {
    /// The selection from before the deletion, with the notes it was in.
    pub before: SelectionWithItsNotes,
    /// The selection after it, with the notes it is in.
    pub after: SelectionWithItsNotes,
}

/// A selection, with the notes its ends are in when they are known, so that their blocks can be read once they are
/// no longer loaded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SelectionWithItsNotes {
    /// The selection.
    pub selection: Selection,
    /// The note of its anchor.
    pub anchor_note: Option<NoteId>,
    /// The note of its head.
    pub head_note: Option<NoteId>,
}

/// What one Undo reverses: one edit, a burst of typing joined into one, or the deletion of a note.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UndoStep {
    /// The patch that makes the step again, with the selection after its last edit.
    pub patch: Patch,
    /// The patch that reverses it, with the selection from before its first edit.
    pub inverse: Patch,
    /// The note the head of the selection from before its first edit was in, when
    /// [`UndoSteps::keep_note_before`](crate::UndoSteps::keep_note_before) was told it, so that its blocks
    /// can be read once they are no longer loaded.
    pub note_before: Option<NoteId>,
    /// The note the step moves to Recently Deleted, whose patches change no block: undoing it takes the note out again.
    pub note_deletion: Option<NoteDeletion>,
}

impl UndoStep {
    pub(crate) const fn of_note_deletion(deletion: NoteDeletion) -> Self {
        let SelectionsOfDeletion { before, after } = deletion.selections;
        Self {
            patch: Patch::unchanged(after.selection),
            inverse: Patch::unchanged(before.selection),
            note_before: before.head_note,
            note_deletion: Some(deletion),
        }
    }

    /// The note the step moves to Recently Deleted, when it deletes one.
    #[must_use]
    pub fn note_deleted(&self) -> Option<NoteId> {
        self.note_deletion.map(|deletion| deletion.note)
    }

    /// The patch that undoes the step, or the one that makes it again.
    #[must_use]
    pub const fn patch_to(&self, undo_or_redo: UndoOrRedo) -> &Patch {
        match undo_or_redo {
            UndoOrRedo::Undo => &self.inverse,
            UndoOrRedo::Redo => &self.patch,
        }
    }

    /// The notes the step changes, in the order its patches name them.
    #[must_use]
    pub fn notes(&self) -> Vec<NoteId> {
        let mut notes: Vec<NoteId> = Vec::new();
        let named = (self.patch.put.iter().chain(&self.inverse.put))
            .map(|put| put.note)
            .chain(
                (self.patch.put_notes.iter().chain(&self.inverse.put_notes))
                    .map(|put_note| put_note.note),
            )
            .chain(
                (self.patch.remove_notes.iter())
                    .chain(&self.inverse.remove_notes)
                    .copied(),
            )
            .chain(self.note_deleted());
        for note in named {
            if !notes.contains(&note) {
                notes.push(note);
            }
        }
        notes
    }

    /// Whether the step puts or removes `block`, either way.
    #[must_use]
    pub fn names_block(&self, block: BlockId) -> bool {
        self.blocks().any(|named| named == block)
    }

    pub(crate) fn changes_nothing(&self) -> bool {
        changes_nothing(&self.patch, &self.inverse)
    }

    pub(crate) fn puts_in_one_character(&self) -> bool {
        let ([after], [before]) = (self.patch.put.as_slice(), self.inverse.put.as_slice()) else {
            return false;
        };
        let (after, before) = (after.block.text(), before.block.text());
        let end = self.patch.selection.head.text_offset.get();
        let grown = after.len().saturating_sub(before.len());
        let start = end.saturating_sub(grown);
        let kept = (after.get(..start), after.get(end..));
        (before.get(..start), before.get(start..)) == kept
            && after.get(start..end).is_some_and(is_one_character)
    }

    pub(crate) fn makes_note(&self, note: NoteId) -> bool {
        self.patch
            .put_notes
            .iter()
            .any(|put_note| put_note.note == note)
    }

    pub(crate) fn notes_added_or_removed(&self) -> impl Iterator<Item = NoteId> {
        self.notes_its_patches_add_or_remove()
            .chain(self.note_deleted())
    }

    pub(crate) fn notes_its_patches_add_or_remove(&self) -> impl Iterator<Item = NoteId> {
        [&self.patch, &self.inverse].into_iter().flat_map(|patch| {
            let put = patch.put_notes.iter().map(|put_note| put_note.note);
            put.chain(patch.remove_notes.iter().copied())
        })
    }

    pub(crate) fn blocks(&self) -> impl Iterator<Item = BlockId> {
        [&self.patch, &self.inverse].into_iter().flat_map(|patch| {
            let put = patch.put.iter().map(|put| put.block.id());
            put.chain(patch.remove.iter().copied())
        })
    }

    /// The note the head of the selection after the step is in, when the step tells it.
    #[must_use]
    pub fn note_after(&self) -> Option<NoteId> {
        if let Some(deletion) = self.note_deletion {
            return deletion.selections.after.head_note;
        }
        let head = self.patch.selection.head.block;
        let stays = head == self.inverse.selection.head.block;
        let put = self.patch.put_of(head).map(|put| put.note);
        put.or_else(|| self.note_before.filter(|_| stays))
    }

    /// Whether the step adds, removes or deletes a whole note, either way.
    #[must_use]
    pub fn adds_or_removes_notes(&self) -> bool {
        self.notes_added_or_removed().next().is_some()
    }

    pub(crate) fn joined(&self, later: &Self) -> Self {
        let mut patch = composed(&self.patch, &later.patch);
        let mut inverse = composed(&later.inverse, &self.inverse);
        let neither_before_nor_after: Vec<BlockId> = patch
            .remove
            .iter()
            .copied()
            .filter(|id| inverse.remove.contains(id))
            .collect();
        patch
            .remove
            .retain(|id| !neither_before_nor_after.contains(id));
        inverse
            .remove
            .retain(|id| !neither_before_nor_after.contains(id));
        let notes_neither_before_nor_after: Vec<NoteId> = patch
            .remove_notes
            .iter()
            .copied()
            .filter(|note| inverse.remove_notes.contains(note))
            .collect();
        for joined in [&mut patch, &mut inverse] {
            joined
                .remove_notes
                .retain(|note| !notes_neither_before_nor_after.contains(note));
        }
        Self {
            patch,
            inverse,
            note_before: self.note_before,
            note_deletion: None,
        }
    }
}

fn composed(earlier: &Patch, later: &Patch) -> Patch {
    let later_puts = |id: BlockId| later.put.iter().any(|put| put.block.id() == id);
    let mut put: Vec<_> = earlier
        .put
        .iter()
        .filter(|put| !later_puts(put.block.id()) && !later.remove.contains(&put.block.id()))
        .cloned()
        .collect();
    put.extend(later.put.iter().cloned());
    let mut remove: Vec<BlockId> = earlier
        .remove
        .iter()
        .copied()
        .filter(|id| !later_puts(*id) && !later.remove.contains(id))
        .collect();
    remove.extend(later.remove.iter().copied());
    let mut put_notes = earlier.put_notes.clone();
    put_notes.retain(|put_note| !later.remove_notes.contains(&put_note.note));
    put_notes.extend(later.put_notes.iter().copied());
    let mut remove_notes = earlier.remove_notes.clone();
    remove_notes.retain(|note| {
        let put_again = later
            .put_notes
            .iter()
            .any(|put_note| put_note.note == *note);
        !put_again && !later.remove_notes.contains(note)
    });
    remove_notes.extend(later.remove_notes.iter().copied());
    Patch {
        put_notes,
        put,
        remove,
        remove_notes,
        selection: later.selection,
    }
}

fn is_one_character(text: &str) -> bool {
    let boundaries = GraphemeClusterSegmenter::new().segment_str(text);
    boundaries.filter(|&boundary| boundary > 0).count() == 1
}
