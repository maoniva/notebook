use notebook_editing::Patch;
use notebook_model::{BlockId, NoteBlock, NoteId, Time};

use super::Saving;
use crate::untouched_notes::UntouchedNotes;

impl Saving {
    /// Keeps what `patch` changes unsaved, but for what it changes of an untouched note.
    pub fn keep_edit(
        &mut self,
        patch: &Patch,
        removed: &[NoteBlock],
        untouched_notes: &UntouchedNotes,
        time: Time,
    ) {
        let is_untouched = |note: NoteId| untouched_notes.holds(note);
        let of_untouched_note = |block: BlockId| {
            (removed.iter()).any(|old| old.block.id() == block && is_untouched(old.note))
        };
        for put in patch.put.iter().filter(|put| !is_untouched(put.note)) {
            self.unsaved.change_block(put.block.id(), Some(put.clone()));
            self.unsaved.change_note(put.note);
            self.saved_heights.remove(&put.note);
        }
        for &block in (patch.remove.iter()).filter(|block| !of_untouched_note(**block)) {
            self.unsaved.change_block(block, None);
        }
        for old in removed.iter().filter(|old| !is_untouched(old.note)) {
            self.unsaved.change_note(old.note);
            self.saved_heights.remove(&old.note);
        }
        for &note in (patch.remove_notes.iter()).filter(|note| !is_untouched(**note)) {
            self.unsaved.remove_note(note);
        }
        self.last_edit = Some(time);
    }

    /// Every block whose last change that is unsaved, or sent and not answered yet, puts it.
    pub fn blocks_last_put(&self) -> impl Iterator<Item = &NoteBlock> {
        (self.sent.iter().map(|(_, sent)| &sent.changes))
            .chain([&self.unsaved])
            .flat_map(|changes| &changes.blocks)
            .filter_map(|(block, put)| {
                let put = put.as_ref()?;
                (self.change_of(*block)?.as_ref() == Some(put)).then_some(put)
            })
    }
}
