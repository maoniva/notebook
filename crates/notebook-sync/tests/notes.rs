use notebook_model::{
    Block, BlockId, BlockParts, Id, Indent, Kind, NoteBlock, NoteId, NotebookId, OrderKey, Time,
};
use notebook_store::{NoteToPut, NotebookToPut, Save};

pub const NINETY_ONE_DAYS_AFTER_THE_HARNESS_START: u64 = 1_807_862_400_000;
pub const CREATED: i64 = 1_763_500_000_000;

pub fn id(bytes: [u8; 10]) -> Id {
    Id::new(Time::from_unix_millis(CREATED), bytes)
}

pub fn notebook_id() -> NotebookId {
    NotebookId::new(id([1, 0, 0, 0, 0, 0, 0, 0, 0, 0]))
}

pub fn note_id(note: u8) -> NoteId {
    NoteId::new(id([2, note, 0, 0, 0, 0, 0, 0, 0, 0]))
}

pub fn block_id(note: u8, number: u8) -> BlockId {
    BlockId::new(id([3, note, 0, number, 0, 0, 0, 0, 0, 0]))
}

/// The order key of the block numbered `number` of a note whose blocks are numbered in order from 0.
pub fn order_key(number: u8) -> OrderKey {
    let mut key = OrderKey::between(None, None);
    for _ in 0..number {
        key = OrderKey::between(Some(&key), None);
    }
    key
}

pub fn note_block(note: u8, number: u8, text: &str) -> NoteBlock {
    block_at(note, number, order_key(number), text)
}

fn block_at(note: u8, number: u8, order_key: OrderKey, text: &str) -> NoteBlock {
    NoteBlock {
        note: note_id(note),
        block: Block::new(BlockParts {
            id: block_id(note, number),
            order_key,
            kind: Kind::Body,
            indent: Indent::new(0).expect("an indent"),
            text: text.to_owned(),
            spans: Vec::new(),
        })
        .expect("a block"),
    }
}

/// The note numbered `note`, in the notebook, holding a block of each of `texts`, numbered in order from 0.
pub fn note_of_blocks(note: u8, texts: impl IntoIterator<Item = String>) -> Save {
    let mut save = Save {
        notes: vec![NoteToPut {
            id: note_id(note),
            notebook: notebook_id(),
            created: Time::from_unix_millis(CREATED),
            modified: Time::from_unix_millis(CREATED),
            written: None,
            deleted: None,
        }],
        ..Save::default()
    };
    let mut key: Option<OrderKey> = None;
    for (index, text) in texts.into_iter().enumerate() {
        let number = u8::try_from(index).expect("at most 256 blocks");
        let next = OrderKey::between(key.as_ref(), None);
        save.blocks
            .push(block_at(note, number, next.clone(), &text));
        key = Some(next);
    }
    save
}

/// A library of the notebook "Journal" holding `notes`.
pub fn library_of(notes: Save) -> Save {
    Save {
        notebooks: vec![NotebookToPut {
            id: notebook_id(),
            name: "Journal".to_owned(),
            created: Time::from_unix_millis(CREATED),
        }],
        ..notes
    }
}

/// A library of note 0, holding a block of each of `texts`.
pub fn library_of_a_note(texts: &[&str]) -> Save {
    library_of(note_of_blocks(
        0,
        texts.iter().map(|text| (*text).to_owned()),
    ))
}

/// A library of a note for each of `blocks_of_notes`, numbered from 0, holding that many blocks.
pub fn library_of_notes(blocks_of_notes: &[u8]) -> Save {
    let mut save = Save::default();
    for (note, blocks) in (0..).zip(blocks_of_notes) {
        let note_save = note_of_blocks(
            note,
            (0..*blocks).map(|number| format!("Block {number} of note {note}")),
        );
        save.notes.extend(note_save.notes);
        save.blocks.extend(note_save.blocks);
    }
    library_of(save)
}
