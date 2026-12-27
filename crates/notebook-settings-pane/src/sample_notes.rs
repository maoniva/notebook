use notebook_model::{
    Block, BlockId, BlockParts, Id, Indent, Kind, ListNumbering, ListPlace, NoteBlock, NoteId,
    OrderKey, Time, list_places,
};

/// The day the second sample note says it was written, as days since the Unix epoch: 19 December 2026.
pub const SAMPLE_WRITTEN_DAY: i32 = 20_806;

const NOTE_ABOVE: u8 = 1;
const NOTE_SHOWN_WHOLE: u8 = 2;

const BLOCKS: [(u8, Kind, &str); 7] = [
    (
        NOTE_ABOVE,
        Kind::Body,
        "We took the long way home, along the river, and it was dark before we reached the bridge.",
    ),
    (NOTE_SHOWN_WHOLE, Kind::LargeHeading, "A day by the sea"),
    (
        NOTE_SHOWN_WHOLE,
        Kind::Body,
        "We set out early, while the sand was still cold, and had the whole bay to ourselves.",
    ),
    (
        NOTE_SHOWN_WHOLE,
        Kind::Body,
        "By noon the wind had turned, so we ate in the shelter of the rocks.",
    ),
    (NOTE_SHOWN_WHOLE, Kind::Bullet, "Bread and cheese"),
    (NOTE_SHOWN_WHOLE, Kind::Bullet, "Two apples"),
    (NOTE_SHOWN_WHOLE, Kind::Bullet, "A flask of tea"),
];
const HEADING: usize = 1;
const SECOND_BODY_BLOCK: usize = 3;
const FIRST_ITEM: usize = 4;
const LAST_ITEM: usize = 6;

/// The fixed text of the appearance preview: the end of one note, then a note with a heading, two body blocks and a
/// list of three items. No library holds them.
#[derive(Debug)]
pub struct SampleNotes {
    blocks: Vec<NoteBlock>,
}

impl Default for SampleNotes {
    fn default() -> Self {
        Self::new()
    }
}

impl SampleNotes {
    /// Makes the sample notes.
    ///
    /// # Panics
    ///
    /// Never: every sample text is one line with no format.
    #[must_use]
    pub fn new() -> Self {
        let blocks = BLOCKS
            .iter()
            .zip(1_u8..)
            .map(|((note, kind, text), number)| NoteBlock {
                note: sample_note(*note),
                block: Block::new(BlockParts {
                    id: BlockId::new(sample_id(number)),
                    order_key: OrderKey::between(None, None),
                    kind: *kind,
                    indent: Indent::new(0).expect("0 is an indent"),
                    text: (*text).to_owned(),
                    spans: Vec::new(),
                })
                .expect("the sample text is one line with no format"),
            })
            .collect();
        Self { blocks }
    }

    /// The note whose end shows above the other.
    #[must_use]
    pub fn note_above(&self) -> NoteId {
        self.blocks[0].note
    }

    /// The note shown whole.
    #[must_use]
    pub fn note_shown_whole(&self) -> NoteId {
        self.blocks[HEADING].note
    }

    /// Their blocks, in order.
    #[must_use]
    pub fn blocks(&self) -> &[NoteBlock] {
        &self.blocks
    }

    /// The place of each block in its list.
    #[must_use]
    pub fn list_places(&self) -> Vec<ListPlace> {
        list_places(&self.blocks, ListNumbering::default(), true)
    }

    /// The heading of the note shown whole.
    #[must_use]
    pub fn heading(&self) -> BlockId {
        self.blocks[HEADING].block.id()
    }

    /// The second body block of the note shown whole.
    #[must_use]
    pub fn second_body_block(&self) -> BlockId {
        self.blocks[SECOND_BODY_BLOCK].block.id()
    }

    /// The first item of its list.
    #[must_use]
    pub fn first_item(&self) -> BlockId {
        self.blocks[FIRST_ITEM].block.id()
    }

    /// The last item of its list.
    #[must_use]
    pub fn last_item(&self) -> BlockId {
        self.blocks[LAST_ITEM].block.id()
    }
}

fn sample_note(number: u8) -> NoteId {
    NoteId::new(sample_id(number))
}

fn sample_id(number: u8) -> Id {
    Id::new(Time::from_unix_millis(0), [number; 10])
}
