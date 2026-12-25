use notebook_model::{
    Block, BlockId, BlockParts, Id, Indent, Kind, NoteId, NotebookId, OrderKey, Time,
};
use notebook_store::{NoteBlock, NoteToPut, NotebookToPut, Save};

use crate::random::SeededNumbers;
use crate::recipe::Recipe;
use crate::text::{made_up_section_break, made_up_text};

const NOTEBOOK_CREATED: Time = Time::from_unix_millis(1_767_225_600_000);
const HOUR_MILLIS: i64 = 3_600_000;
const TEXT_NOTE_SEED: u64 = 7;
const TEXT_NOTEBOOK_NAME: &str = "Notebook of a text file";

impl Recipe {
    /// Everything the recipe's library holds, as one save: its notebooks, their notes and the notes' blocks.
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
        for other in self.other_notebooks {
            let notebook = NotebookId::new(Id::new(NOTEBOOK_CREATED, numbers.bytes()));
            save.notebooks.push(NotebookToPut {
                id: notebook,
                name: other.name.to_owned(),
                created: NOTEBOOK_CREATED,
            });
            for note_index in 0..other.note_count {
                let block_count = numbers.number_from(self.fewest_blocks, self.most_blocks);
                let note = made_up_note(&mut numbers, notebook, note_index);
                save.blocks.extend(made_up_blocks(
                    &mut numbers,
                    note.id,
                    note.created,
                    block_count,
                ));
                save.notes.push(note);
            }
        }
        save
    }

    /// The text of the recipe's library as plain text, for a view that shows text alone: each block's text a line,
    /// note after note as they were made, with an empty line between two notes.
    #[must_use]
    pub fn plain_text(&self) -> String {
        let save = self.content();
        let mut text = String::new();
        let mut note = None;
        for note_block in &save.blocks {
            if note.is_some_and(|note| note != note_block.note) {
                text.push('\n');
            }
            note = Some(note_block.note);
            text.push_str(note_block.block.text());
            text.push('\n');
        }
        text
    }
}

/// A library of one notebook holding a note for each of `texts`, in order, with a body block for each line.
///
/// It is for a library whose text a test chooses, such as the note a text input scenario compares with the
/// platform's own text view.
///
/// # Panics
///
/// Panics when a text holds 2^32 lines or more, or there are 2^32 texts or more.
#[must_use]
pub fn notes_of_lines(texts: &[&str]) -> Save {
    let mut numbers = SeededNumbers::new(TEXT_NOTE_SEED);
    let notebook = NotebookId::new(Id::new(NOTEBOOK_CREATED, numbers.bytes()));
    let mut notes = Vec::new();
    let mut blocks = Vec::new();
    for (note_index, text) in (0..).zip(texts) {
        let created = Time::from_unix_millis(
            NOTEBOOK_CREATED.unix_millis() + i64::from(note_index) * HOUR_MILLIS,
        );
        let note = NoteToPut {
            id: NoteId::new(Id::new(created, numbers.bytes())),
            notebook,
            created,
            modified: created,
            written: None,
            deleted: None,
        };
        blocks.extend(blocks_of_lines(&mut numbers, note, text));
        notes.push(note);
    }
    Save {
        notebooks: vec![NotebookToPut {
            id: notebook,
            name: TEXT_NOTEBOOK_NAME.to_owned(),
            created: NOTEBOOK_CREATED,
        }],
        notes,
        blocks,
        ..Save::default()
    }
}

fn blocks_of_lines(numbers: &mut SeededNumbers, note: NoteToPut, text: &str) -> Vec<NoteBlock> {
    let lines: Vec<&str> = text.lines().collect();
    let block_count = u32::try_from(lines.len()).expect("fewer than 2^32 lines");
    (0..)
        .zip(&lines)
        .map(|(block_index, line)| {
            let created =
                Time::from_unix_millis(note.created.unix_millis() + i64::from(block_index));
            let block = Block::new(BlockParts {
                id: BlockId::new(Id::new(created, numbers.bytes())),
                order_key: evenly_spread_order_key(block_index, block_count),
                kind: Kind::Body,
                indent: Indent::new(0).expect("indent 0"),
                text: (*line).to_owned(),
                spans: Vec::new(),
                sources: Vec::new(),
                annotations: Vec::new(),
            })
            .expect("a line of text is a valid block");
            NoteBlock {
                note: note.id,
                block,
            }
        })
        .collect()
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
        written: None,
        deleted: None,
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
            let kind = kind_after(numbers, previous_kind);
            previous_kind = Some(kind);
            let indent = indent_after(numbers, kind, previous_indent);
            previous_indent = Some(indent);
            let made_up = if kind == Kind::Body && numbers.chance(1, 12) {
                made_up_section_break(numbers)
            } else {
                let word_count = made_up_word_count(numbers);
                made_up_text(numbers, word_count)
            };
            let created =
                Time::from_unix_millis(note_created.unix_millis() + i64::from(block_index));
            let block = Block::new(BlockParts {
                id: BlockId::new(Id::new(created, numbers.bytes())),
                order_key: evenly_spread_order_key(block_index, block_count),
                kind,
                indent: Indent::new(indent).expect("an indent from 0 to 8"),
                text: made_up.text,
                spans: made_up.spans,
                sources: Vec::new(),
                annotations: Vec::new(),
            })
            .expect("made-up text is a valid block");
            NoteBlock { note, block }
        })
        .collect()
}

fn kind_after(numbers: &mut SeededNumbers, previous_kind: Option<Kind>) -> Kind {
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
        Some(Kind::Checkbox { .. }) if numbers.chance(4, 5) => {
            return Kind::Checkbox {
                checked: numbers.chance(1, 3),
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
        _ => Kind::Checkbox {
            checked: numbers.chance(1, 3),
        },
    }
}

fn indent_after(numbers: &mut SeededNumbers, kind: Kind, previous_indent: Option<u8>) -> u8 {
    let Some(previous_indent) = previous_indent else {
        return 0;
    };
    match kind {
        Kind::Bullet | Kind::Dash | Kind::Numbered | Kind::Checkbox { .. } => {
            match numbers.number_from(1, 10) {
                1..=4 => (previous_indent + 1).min(Indent::DEEPEST),
                5..=7 => previous_indent,
                _ => previous_indent.saturating_sub(1),
            }
        }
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

pub fn evenly_spread_order_key(block_index: u32, block_count: u32) -> OrderKey {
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
