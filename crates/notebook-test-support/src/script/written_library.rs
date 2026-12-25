use notebook_model::{
    Block, BlockId, BlockParts, Id, Indent, Kind, NoteId, NotebookId, Span, TextOffset, Time,
};
use notebook_store::{NoteBlock, NoteToPut, NotebookToPut, Save};

use crate::content::evenly_spread_order_key;
use crate::random::SeededNumbers;
use crate::script::Failure;
use crate::script::block_lines::SpanLine;

const FIRST_NOTE_CREATED: Time = Time::from_unix_millis(1_767_225_600_000);
const HOUR_MILLIS: i64 = 3_600_000;
const SEED: u64 = 24;

/// The name of the notebook that holds the notes a script writes before it names a notebook.
pub const DEFAULT_NOTEBOOK_NAME: &str = "Notebook written in a script";

/// The notebooks a script writes, in the order it names them, and their notes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WrittenNotebooks {
    pub names: Vec<String>,
    pub notes: Vec<WrittenNote>,
}

/// A note written in a script, from the line that starts it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WrittenNote {
    pub line: usize,
    /// Which of the script's notebooks holds it.
    pub notebook: usize,
    pub dates: WrittenNoteDates,
    pub blocks: Vec<WrittenBlock>,
}

/// The dates a script gives a note on the line that starts it: a written day, and when it was modified when that is
/// not when it was created.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WrittenNoteDates {
    pub written: Option<i32>,
    pub modified: Option<Time>,
}

/// A block written in a script, on its own line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WrittenBlock {
    pub line: usize,
    pub kind: Kind,
    pub indent: Indent,
    pub text: String,
    pub spans: Vec<SpanLine>,
}

/// The library that `written` describes, as one save: its notebooks, whose notes are created an hour apart in the
/// order the script writes them, with fixed ids and order keys.
pub fn written_library(written: &WrittenNotebooks) -> Result<Save, Failure> {
    let mut numbers = SeededNumbers::new(SEED);
    let mut save = Save {
        notebooks: notebooks_to_put(&written.names, &mut numbers),
        ..Save::default()
    };
    let notebooks: Vec<NotebookId> = save.notebooks.iter().map(|notebook| notebook.id).collect();
    for (hours_after_first, note) in (0..).zip(&written.notes) {
        let notebook = notebooks[note.notebook];
        let created = Time::from_unix_millis(
            FIRST_NOTE_CREATED.unix_millis() + hours_after_first * HOUR_MILLIS,
        );
        let id = NoteId::new(Id::new(created, numbers.bytes()));
        save.notes.push(NoteToPut {
            id,
            notebook,
            created,
            modified: note.dates.modified.unwrap_or(created),
            written: note.dates.written,
            deleted: None,
        });
        let block_count =
            u32::try_from(note.blocks.len()).expect("a note of fewer than 2^32 blocks");
        for (block_index, written) in (0..).zip(&note.blocks) {
            let refused = |message: String| Failure {
                line: written.line,
                message,
            };
            let offset = |byte| {
                TextOffset::new(&written.text, byte)
                    .map_err(|refusal| refused(format!("a span is off the text: {refusal}")))
            };
            let spans = written
                .spans
                .iter()
                .map(|span| {
                    Ok(Span {
                        start: offset(span.start)?,
                        end: offset(span.end)?,
                        formats: span.formats,
                    })
                })
                .collect::<Result<Vec<_>, Failure>>()?;
            let block = Block::new(BlockParts {
                id: BlockId::new(Id::new(
                    Time::from_unix_millis(created.unix_millis() + i64::from(block_index)),
                    numbers.bytes(),
                )),
                order_key: evenly_spread_order_key(block_index, block_count),
                kind: written.kind,
                indent: written.indent,
                text: written.text.clone(),
                spans,
                sources: Vec::new(),
                annotations: Vec::new(),
            })
            .map_err(|refusal| refused(format!("the block is refused: {refusal:?}")))?;
            save.blocks.push(NoteBlock { note: id, block });
        }
    }
    Ok(save)
}

fn notebooks_to_put(names: &[String], numbers: &mut SeededNumbers) -> Vec<NotebookToPut> {
    names
        .iter()
        .map(|name| NotebookToPut {
            id: NotebookId::new(Id::new(FIRST_NOTE_CREATED, numbers.bytes())),
            name: name.clone(),
            created: FIRST_NOTE_CREATED,
        })
        .collect()
}
