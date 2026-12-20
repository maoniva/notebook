use crate::{Block, Indent, Kind, NoteBlock, NoteId};

const INDENT_COUNT: usize = Indent::DEEPEST as usize + 1;

/// Works out the number of each numbered item from the blocks before it, given one block at a time in notebook
/// order.
///
/// A numbered item counts the numbered items at its indent back to the nearest block that is shallower, or that is at
/// its indent and is not a list item, or to the start of its note. Child blocks between two items, being deeper, do
/// not restart the count, and nor does a bullet, dash or checkbox list item at the same indent.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ListNumbering {
    note: Option<NoteId>,
    counts: [u32; INDENT_COUNT],
}

impl ListNumbering {
    /// Takes the next block, of `note`, and gives its number when it is a numbered item.
    pub fn number(&mut self, note: NoteId, block: &Block) -> Option<u32> {
        if self.note != Some(note) {
            self.note = Some(note);
            self.counts = [0; INDENT_COUNT];
        }
        let indent = usize::from(block.indent().get());
        for deeper in &mut self.counts[indent + 1..] {
            *deeper = 0;
        }
        let count = &mut self.counts[indent];
        match block.kind() {
            Kind::Numbered => {
                *count += 1;
                Some(*count)
            }
            Kind::Bullet | Kind::Dash | Kind::Checkbox { .. } => None,
            Kind::Body | Kind::LargeHeading | Kind::SmallHeading => {
                *count = 0;
                None
            }
        }
    }

    /// The number of each of `blocks`, the next blocks in notebook order, or `None` for a block that is not a
    /// numbered item.
    pub fn numbers_of(mut self, blocks: &[NoteBlock]) -> impl Iterator<Item = Option<u32>> {
        blocks
            .iter()
            .map(move |note_block| self.number(note_block.note, &note_block.block))
    }
}

/// Works out the [`ListNumbering`] in force before a block from the blocks above it in its note, given one at a time
/// nearest first, as storage reads them without reading the blocks themselves.
///
/// Every indent starts open. A block closes every deeper indent; at its own indent, a numbered item counts while that
/// indent is open, a bullet, dash or checkbox list item leaves it, and any other block closes it. Once every indent is
/// closed, no block further up changes the numbering.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListNumberingAbove {
    note: NoteId,
    counts: [u32; INDENT_COUNT],
    open_indents: usize,
}

impl ListNumberingAbove {
    /// Starts below the blocks above a block of `note`, with none taken yet.
    #[must_use]
    pub const fn new(note: NoteId) -> Self {
        Self {
            note,
            counts: [0; INDENT_COUNT],
            open_indents: INDENT_COUNT,
        }
    }

    /// Takes the next block up, by its kind and indent.
    pub fn take_block_above(&mut self, kind: Kind, indent: Indent) {
        let indent = usize::from(indent.get());
        self.open_indents = self.open_indents.min(indent + 1);
        if indent >= self.open_indents {
            return;
        }
        match kind {
            Kind::Numbered => self.counts[indent] += 1,
            Kind::Bullet | Kind::Dash | Kind::Checkbox { .. } => {}
            Kind::Body | Kind::LargeHeading | Kind::SmallHeading => self.open_indents = indent,
        }
    }

    /// Whether every indent is closed, so that no block further up changes the numbering.
    #[must_use]
    pub const fn is_settled(&self) -> bool {
        self.open_indents == 0
    }

    /// The numbering in force before the block, from the blocks taken so far: the whole of it once
    /// [`Self::is_settled`], or when the blocks taken reach the start of the note.
    #[must_use]
    pub const fn list_numbering(&self) -> ListNumbering {
        ListNumbering {
            note: Some(self.note),
            counts: self.counts,
        }
    }
}
