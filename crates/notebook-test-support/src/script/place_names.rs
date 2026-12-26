use std::fmt;

use crate::script::words::Values;

/// A block of the script's library, by the number of its note in the notebook and its number in the note, from 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BlockName {
    pub note: usize,
    pub block: usize,
}

impl fmt::Display for BlockName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "note {} block {}", self.note, self.block)
    }
}

/// A text position of the script's library: a block by its name, and a text offset in UTF-8 bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PositionName {
    pub block: BlockName,
    pub text_offset: usize,
}

impl fmt::Display for PositionName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} offset {}", self.block, self.text_offset)
    }
}

/// A viewport anchor saved in the library file between two launches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SavedAnchor {
    pub block: BlockName,
    pub distance_below_viewport_top: i32,
}

pub fn block_name(values: &mut Values) -> Result<BlockName, String> {
    values.exactly("note")?;
    let note = values.number("a note's number, from 1")?;
    values.exactly("block")?;
    let block = values.number("a block's number in its note, from 1")?;
    Ok(BlockName { note, block })
}

pub fn position_name(values: &mut Values) -> Result<PositionName, String> {
    let block = block_name(values)?;
    values.exactly("offset")?;
    let offset = values.number("a text offset in bytes")?;
    Ok(PositionName {
        block,
        text_offset: offset,
    })
}
