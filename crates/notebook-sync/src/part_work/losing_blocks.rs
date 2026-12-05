use notebook_model::{BlockId, NoteId};
use notebook_store::{ChangeNumber, Content, ContentId, PartTransaction, StoreError};

use super::{ReadRecord, RecordToRead};

/// A note that blocks of a slice leave, as read for its merge.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NoteLosingBlocks {
    /// The note.
    pub note: NoteId,
    /// Up to one more of its blocks than leave it, by id, so that a block not leaving is among them if one is held.
    pub blocks: Vec<BlockId>,
    /// The change number of the block the note is given when none is left, whose id is the note's.
    pub given_block_change_number: Option<ChangeNumber>,
    /// Whether a block of the note's id is stored in another note, so that the block the note is given takes a new
    /// id.
    pub given_block_id_in_another_note: bool,
}

pub fn read_notes_losing_blocks(
    transaction: &mut PartTransaction<'_>,
    to_read: &[RecordToRead],
    records: &[ReadRecord],
) -> Result<Vec<NoteLosingBlocks>, StoreError> {
    let mut leaving: Vec<(NoteId, u32)> = Vec::new();
    for read in records {
        let Some(Content::Block(stored)) = &read.stored.content else {
            continue;
        };
        let server_note = to_read
            .iter()
            .find(|record| record.id == read.id)
            .and_then(|record| record.server_place.as_ref())
            .map(|(note, _)| *note);
        if server_note == Some(stored.note) {
            continue;
        }
        match leaving.iter_mut().find(|(note, _)| *note == stored.note) {
            Some((_, count)) => *count += 1,
            None => leaving.push((stored.note, 1)),
        }
    }
    let mut notes = Vec::new();
    for (note, count) in leaving {
        let Some(Content::Note(stored)) = transaction.read_content(ContentId::Note(note))?.content
        else {
            continue;
        };
        if stored.deleted.is_some() {
            continue;
        }
        let given_block = transaction.read_content(ContentId::Block(BlockId::new(note.id())))?;
        notes.push(NoteLosingBlocks {
            note,
            blocks: transaction.read_block_ids_of_note(note, count + 1)?,
            given_block_change_number: given_block.change_number,
            given_block_id_in_another_note: matches!(
                given_block.content,
                Some(Content::Block(stored)) if stored.note != note
            ),
        });
    }
    Ok(notes)
}
