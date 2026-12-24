use crate::{Indent, ListNumbering, NoteBlock};

const INDENT_COUNT: usize = Indent::DEEPEST as usize + 1;

/// Where a block stands in its list, as it is drawn: its number, and whether the list goes on to another list item.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct ListPlace {
    /// The number of a numbered item, or `None` for a block of another kind.
    pub number: Option<u32>,
    /// Whether the block is a list item or a child block and another list item of its list comes after it, with
    /// nothing but child blocks between them.
    pub item_follows: bool,
}

/// The place of each of `blocks`, which follow one another in notebook order, in its list.
///
/// `numbering` is the one in force before the first. Where `starts_inside_note`, the first may have blocks of its note
/// before it that are not given, and it and the blocks after it are taken for child blocks where a list item among
/// those could be their parent block. A list goes no further than the last block given.
#[must_use]
pub fn list_places(
    blocks: &[NoteBlock],
    numbering: ListNumbering,
    starts_inside_note: bool,
) -> Vec<ListPlace> {
    let mut places: Vec<ListPlace> = numbering
        .numbers_of(blocks)
        .map(|number| ListPlace {
            number,
            item_follows: false,
        })
        .collect();
    let mut items_open_at = [starts_inside_note; INDENT_COUNT];
    for (index, note_block) in blocks.iter().enumerate() {
        if index > 0 && blocks[index - 1].note != note_block.note {
            items_open_at = [false; INDENT_COUNT];
        }
        let indent = usize::from(note_block.block.indent().get());
        let is_item = note_block.block.kind().is_list_item();
        items_open_at[indent..].fill(false);
        items_open_at[indent] = is_item;
        places[index].item_follows = is_item || items_open_at[..indent].contains(&true);
    }
    let mut item_ahead = false;
    for index in (0..blocks.len()).rev() {
        let is_last_of_note = blocks
            .get(index + 1)
            .is_none_or(|next| next.note != blocks[index].note);
        let in_list = places[index].item_follows;
        places[index].item_follows = in_list && item_ahead && !is_last_of_note;
        item_ahead =
            blocks[index].block.kind().is_list_item() || (in_list && places[index].item_follows);
    }
    places
}
