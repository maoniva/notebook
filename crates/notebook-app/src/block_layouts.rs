use notebook_drawing::ListNumbering;
use notebook_store::NoteBlock;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LayingOut {
    EveryLoadedBlock,
    OnlyBlocksLaidOut,
}

pub fn list_numbers(loaded_blocks: &[NoteBlock]) -> Vec<Option<u32>> {
    let mut numbering = ListNumbering::default();
    loaded_blocks
        .iter()
        .map(|note_block| numbering.number(note_block.note, &note_block.block))
        .collect()
}
