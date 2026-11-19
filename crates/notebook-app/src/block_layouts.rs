use std::collections::HashMap;
use std::collections::hash_map::Entry;

use notebook_drawing::{BlockLayout, ListNumbering, lay_out_block};
use notebook_model::BlockId;
use notebook_store::NoteBlock;
use text_layout::{Fonts, TextLayoutEnvironment};

pub fn lay_out_loaded_blocks(
    fonts: &mut Fonts,
    layouts: &mut HashMap<BlockId, BlockLayout>,
    loaded_blocks: &[NoteBlock],
    environment: TextLayoutEnvironment,
) {
    let mut numbering = ListNumbering::default();
    for note_block in loaded_blocks {
        let block = &note_block.block;
        let list_number = numbering.number(note_block.note, block);
        match layouts.entry(block.id()) {
            Entry::Occupied(laid_out) if laid_out.get().list_number() == list_number => {}
            Entry::Occupied(mut laid_out) => {
                laid_out.insert(lay_out_block(fonts, block, list_number, environment));
            }
            Entry::Vacant(vacant) => {
                vacant.insert(lay_out_block(fonts, block, list_number, environment));
            }
        }
    }
}
