use notebook_editing::Patch;
use notebook_model::NoteBlock;

/// Applies `patch` to `blocks`, loaded blocks next to each other in notebook order.
///
/// It removes the blocks the patch removes, and puts each block it puts in place of the block of the same id, or
/// among the blocks of its note at its order key.
///
/// A block put into a note with no loaded block is not placed, since where its note sits among the loaded notes is
/// not known. No edit puts one yet.
pub fn apply_patch(blocks: &mut Vec<NoteBlock>, patch: &Patch) {
    blocks.retain(|note_block| !patch.remove.contains(&note_block.block.id()));
    for put in &patch.put {
        let same_id = blocks
            .iter()
            .position(|note_block| note_block.block.id() == put.block.id());
        if let Some(place) = same_id {
            let kept_in_place = blocks[place].note == put.note
                && blocks[place].block.order_key() == put.block.order_key();
            if kept_in_place {
                blocks[place] = put.clone();
                continue;
            }
            blocks.remove(place);
        }
        let in_note = |note_block: &NoteBlock| note_block.note == put.note;
        let Some(first) = blocks.iter().position(in_note) else {
            continue;
        };
        let after_note = blocks[first..]
            .iter()
            .position(|note_block| !in_note(note_block))
            .map_or(blocks.len(), |other| first + other);
        let place = blocks[first..after_note]
            .iter()
            .position(|note_block| note_block.block.order_key() > put.block.order_key())
            .map_or(after_note, |later| first + later);
        blocks.insert(place, put.clone());
    }
}
