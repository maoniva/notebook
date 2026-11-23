use notebook_model::ListNumbering;
use notebook_store::NoteBlock;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LayingOut {
    EveryLoadedBlock,
    OnlyBlocksLaidOut,
}

pub fn list_numbers(
    numbering_before: &ListNumbering,
    loaded_blocks: &[NoteBlock],
) -> Vec<Option<u32>> {
    let mut numbering = numbering_before.clone();
    loaded_blocks
        .iter()
        .map(|note_block| numbering.number(note_block.note, &note_block.block))
        .collect()
}
