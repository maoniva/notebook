use notebook_model::{
    Block, BlockId, BlockParts, Id, Indent, Kind, NoteId, NotebookId, OrderKey, Time,
};
use notebook_store::{NoteBlock, NoteToPut, NotebookToPut, Save};

use crate::random::SeededNumbers;
use crate::recipe::Recipe;
use crate::text::made_up_text;

const NOTEBOOK_CREATED: Time = Time::from_unix_millis(1_767_225_600_000);
const HOUR_MILLIS: i64 = 3_600_000;

impl Recipe {
    /// Everything the recipe's library holds, as one save: one notebook, its notes and their blocks.
    ///
    /// The same recipe always gives the same save.
    #[must_use]
    pub fn content(&self) -> Save {
        let mut numbers = SeededNumbers::new(self.seed);
        let notebook = NotebookId::new(Id::new(NOTEBOOK_CREATED, numbers.bytes()));
        let mut save = Save {
            notebooks: vec![NotebookToPut {
                id: notebook,
                name: self.notebook_name.to_owned(),
                created: NOTEBOOK_CREATED,
            }],
            ..Save::default()
        };
        for note_index in 0..self.note_count {
            let block_count = self
                .long_note_block_count(note_index)
                .unwrap_or_else(|| numbers.number_from(self.fewest_blocks, self.most_blocks));
            let note = made_up_note(&mut numbers, notebook, note_index);
            save.blocks.extend(made_up_blocks(
                &mut numbers,
                note.id,
                note.created,
                block_count,
            ));
            save.notes.push(note);
        }
        save
    }
}

fn made_up_note(numbers: &mut SeededNumbers, notebook: NotebookId, note_index: u32) -> NoteToPut {
    let hours_after_notebook = i64::from(note_index) * 20 + i64::from(numbers.number_from(0, 19));
    let created =
        Time::from_unix_millis(NOTEBOOK_CREATED.unix_millis() + hours_after_notebook * HOUR_MILLIS);
    let hours_changed_after = i64::from(numbers.number_from(0, 24 * 30));
    NoteToPut {
        id: NoteId::new(Id::new(created, numbers.bytes())),
        notebook,
        created,
        modified: Time::from_unix_millis(created.unix_millis() + hours_changed_after * HOUR_MILLIS),
    }
}

fn made_up_blocks(
    numbers: &mut SeededNumbers,
    note: NoteId,
    note_created: Time,
    block_count: u32,
) -> Vec<NoteBlock> {
    let mut previous_indent = None;
    let mut previous_kind = None;
    (0..block_count)
        .map(|block_index| {
            let kind = made_up_kind(numbers, previous_kind);
            previous_kind = Some(kind);
            let indent = next_indent(numbers, kind, previous_indent);
            previous_indent = Some(indent);
            let word_count = made_up_word_count(numbers);
            let made_up = made_up_text(numbers, word_count);
            let created =
                Time::from_unix_millis(note_created.unix_millis() + i64::from(block_index));
            let block = Block::new(BlockParts {
                id: BlockId::new(Id::new(created, numbers.bytes())),
                order_key: order_key(block_index, block_count),
                kind,
                indent: Indent::new(indent).expect("an indent from 0 to 8"),
                text: made_up.text,
                spans: made_up.spans,
            })
            .expect("made-up text is a valid block");
            NoteBlock { note, block }
        })
        .collect()
}

/// The kind of a block after a block of `previous_kind`, or of the first block of a note.
///
/// A note often starts with a heading, and a list item is often followed by another of its kind, so lists run long
/// enough to nest deeply.
fn made_up_kind(numbers: &mut SeededNumbers, previous_kind: Option<Kind>) -> Kind {
    match previous_kind {
        None if numbers.chance(1, 2) => {
            return if numbers.chance(1, 2) {
                Kind::LargeHeading
            } else {
                Kind::SmallHeading
            };
        }
        Some(Kind::Bullet | Kind::Numbered) if numbers.chance(4, 5) => {
            return previous_kind.expect("a previous kind");
        }
        Some(Kind::Task { .. }) if numbers.chance(4, 5) => {
            return Kind::Task {
                done: numbers.chance(1, 3),
            };
        }
        _ => {}
    }
    match numbers.number_from(1, 100) {
        1..=45 => Kind::Body,
        46..=49 => Kind::LargeHeading,
        50..=57 => Kind::SmallHeading,
        58..=72 => Kind::Bullet,
        73..=84 => Kind::Numbered,
        _ => Kind::Task {
            done: numbers.chance(1, 3),
        },
    }
}

/// The indent of a block of `kind` after a block at `previous_indent`, or as the first block of its note.
///
/// A list item goes at most one deeper than the block before it and starts a note at 0. A body block sometimes
/// keeps the indent before it, and a heading goes back to the margin.
fn next_indent(numbers: &mut SeededNumbers, kind: Kind, previous_indent: Option<u8>) -> u8 {
    let Some(previous_indent) = previous_indent else {
        return 0;
    };
    match kind {
        Kind::Bullet | Kind::Numbered | Kind::Task { .. } => match numbers.number_from(1, 10) {
            1..=4 => (previous_indent + 1).min(Indent::DEEPEST),
            5..=7 => previous_indent,
            _ => previous_indent.saturating_sub(1),
        },
        Kind::Body if numbers.chance(1, 3) => previous_indent,
        Kind::Body | Kind::LargeHeading | Kind::SmallHeading => 0,
    }
}

fn made_up_word_count(numbers: &mut SeededNumbers) -> u32 {
    match numbers.number_from(1, 100) {
        1..=3 => 0,
        4..=10 => numbers.number_from(1, 3),
        11..=75 => numbers.number_from(4, 25),
        76..=97 => numbers.number_from(26, 80),
        _ => numbers.number_from(150, 400),
    }
}

/// The order key of the block at `block_index` among `block_count` blocks: keys of one length, spread evenly, so
/// an edit can put a block between any two.
fn order_key(block_index: u32, block_count: u32) -> OrderKey {
    let mut digit_count = 1;
    while 255_u64.pow(digit_count) < u64::from(block_count) {
        digit_count += 1;
    }
    let mut rest = block_index;
    let mut bytes = vec![0; digit_count as usize];
    for byte in bytes.iter_mut().rev() {
        *byte = u8::try_from(rest % 255).expect("a remainder below 255") + 1;
        rest /= 255;
    }
    OrderKey::from_bytes(bytes).expect("no digit is zero")
}
