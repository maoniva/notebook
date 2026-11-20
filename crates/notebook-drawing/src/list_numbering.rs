use notebook_model::{Block, Indent, Kind, NoteId};

const INDENT_COUNT: usize = Indent::DEEPEST as usize + 1;

/// Works out the number of each numbered item from the blocks before it, given one block at a time in notebook
/// order.
///
/// A numbered item counts the numbered items at its indent back to the nearest block that is shallower, or that
/// is at its indent and is not a list item, or to the start of its note. Child blocks between two items, being
/// deeper, do not restart the count, and nor does a bullet or checkbox list item at the same indent.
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
            Kind::Bullet | Kind::Checkbox { .. } => None,
            Kind::Body | Kind::LargeHeading | Kind::SmallHeading => {
                *count = 0;
                None
            }
        }
    }
}
