use std::collections::HashSet;

use notebook_app::NotebookApp;
use notebook_model::{Block, BlockId, NoteId, NoteSummary, TextPosition, Time};

use crate::LibraryRows;
use crate::script::block_lines::{BlockLine, SpanLine};

/// What the notebook holds: each note in order, and which blocks hold them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Content {
    notes: Vec<NoteHeld>,
    block_order: Vec<BlockId>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct NoteHeld {
    made: Option<(NoteId, Time)>,
    lines: Vec<BlockLine>,
}

impl NoteHeld {
    fn new<'a>(note: NoteId, created: Time, blocks: impl Iterator<Item = &'a Block>) -> Self {
        let (lines, blanks): (Vec<BlockLine>, Vec<bool>) = blocks
            .map(|block| (line_of(block), block.is_blank()))
            .unzip();
        let blank = blanks.into_iter().all(|blank| blank);
        Self {
            made: (!blank).then_some((note, created)),
            lines,
        }
    }
}

/// Where one end of a selection is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelectionEnd {
    InBlock(BlockId, usize),
    /// In a blank note, named by the number of its block alone, as for [`NoteHeld::made`].
    InBlankNote(usize),
}

/// Where a selection starts and ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Selected {
    pub anchor: SelectionEnd,
    pub head: SelectionEnd,
}

/// The notebook at one time: what it holds, and what is selected in it.
#[derive(Clone, Debug)]
pub struct Seen {
    pub content: Content,
    pub selected: Option<Selected>,
}

fn line_of(block: &Block) -> BlockLine {
    BlockLine {
        kind: block.kind(),
        indent: block.indent(),
        text: block.text().to_owned(),
        spans: block.spans().iter().map(SpanLine::from).collect(),
    }
}

impl Content {
    /// What `app` holds in memory, when every block of the notebook is loaded.
    pub fn loaded_in(app: &NotebookApp) -> Option<Self> {
        app.with_loaded_run(|run| {
            (run.reaches_start && run.reaches_end).then(|| {
                let notes = app.notes();
                let held = notes.iter().map(|note| {
                    let blocks = run.blocks_of(note.id).map(|held| &held.block);
                    NoteHeld::new(note.id, note.created, blocks)
                });
                Self {
                    notes: held.collect(),
                    block_order: run.blocks.iter().map(|held| held.block.id()).collect(),
                }
            })
        })
    }

    /// What the library file holds of the notes `app` shows, once `app` has saved everything, and beside them the
    /// notes the file does not hold, as the app shows them. Only an untouched note may be missing from the file, since
    /// no save holds one, so none of `once_written_in`, the notes the run saw text in, may be.
    pub fn saved_by(
        app: &NotebookApp,
        rows: &LibraryRows,
        once_written_in: &HashSet<NoteId>,
    ) -> Result<Self, String> {
        let live = (rows.notes.iter()).filter(|(note, _)| note.deleted.is_none());
        let mut saved = 0;
        let mut block_order = Vec::new();
        let notes = (app.notes().iter())
            .map(|shown| {
                if let Some((note, blocks)) = live.clone().find(|(note, _)| note.id == shown.id) {
                    saved += 1;
                    block_order.extend(blocks.iter().map(Block::id));
                    return Ok(NoteHeld::new(note.id, note.created, blocks.iter()));
                }
                if once_written_in.contains(&shown.id) {
                    return Err(
                        "the library file does not hold a note that once held text".to_owned()
                    );
                }
                let blocks = blank_blocks_loaded_in(app, shown)?;
                block_order.extend(blocks.iter().map(Block::id));
                Ok(NoteHeld::new(shown.id, shown.created, blocks.iter()))
            })
            .collect::<Result<_, String>>()?;
        let in_file = live.count();
        if saved != in_file {
            return Err(format!(
                "the app shows {saved} of the notes its library file holds, but the file holds {in_file}"
            ));
        }
        Ok(Self { notes, block_order })
    }

    /// The notes of `app` the library file holds, which are those there when it is opened again.
    pub fn in_library_file(app: &NotebookApp, rows: &LibraryRows) -> Self {
        let shown = app.notes();
        let in_file = (shown.iter()).filter_map(|shown| {
            (rows.notes.iter()).find(|(note, _)| note.id == shown.id && note.deleted.is_none())
        });
        Self {
            notes: (in_file.clone())
                .map(|(note, blocks)| NoteHeld::new(note.id, note.created, blocks.iter()))
                .collect(),
            block_order: in_file
                .flat_map(|(_, blocks)| blocks.iter().map(Block::id))
                .collect(),
        }
    }

    /// Whether the notebook holds no note.
    pub const fn is_empty(&self) -> bool {
        self.notes.is_empty()
    }

    /// Whether this and `other` read the same but for their blank notes, which come and go with no undo step.
    pub fn reads_the_same_without_blank_notes(&self, other: &Self) -> bool {
        let written = |content: &Self| {
            let notes = content.notes.iter().filter(|note| note.made.is_some());
            notes.cloned().collect::<Vec<_>>()
        };
        written(self) == written(other)
    }

    /// Whether the notes of this and `other` read the same, whichever blocks hold the text.
    pub fn reads_the_same(&self, other: &Self) -> bool {
        self.notes == other.notes
    }

    /// Whether the notebook holds one blank note and no other, as the app leaves it once its last note goes.
    pub const fn is_one_blank_note(&self) -> bool {
        matches!(self.notes.as_slice(), [note] if note.made.is_none())
    }

    /// Whether the notebook holds a blank note beside others, as Undo leaves one when it reads the note it brings back
    /// in place of the blank one (`docs/not-yet.md`, the untouched note that vanishes when the caret leaves it), or
    /// once text was typed in the blank one.
    pub fn holds_a_blank_note_among_others(&self) -> bool {
        self.notes.len() > 1 && self.notes.iter().any(|note| note.made.is_none())
    }

    /// What differs between this, which was expected, and `held`, in a few words.
    pub fn difference_from(&self, held: &Self) -> String {
        if self.notes.len() != held.notes.len() {
            let (expected, held) = (self.notes.len(), held.notes.len());
            return format!("{expected} notes were expected, but there are {held}");
        }
        let said = |lines: &[BlockLine]| {
            let words: Vec<String> = lines.iter().map(ToString::to_string).collect();
            words.join(", ")
        };
        let differing = (1..)
            .zip(self.notes.iter().zip(&held.notes))
            .find(|(_, (expected, held))| expected != held);
        differing.map_or_else(
            || "nothing differs".to_owned(),
            |(number, (expected, held))| {
                let another = if expected.made == held.made {
                    ""
                } else {
                    ", and is another note"
                };
                format!(
                    "note {number} was expected to hold {}, but it holds {}{another}",
                    said(&expected.lines),
                    said(&held.lines)
                )
            },
        )
    }
}

fn blank_blocks_loaded_in(app: &NotebookApp, note: &NoteSummary) -> Result<Vec<Block>, String> {
    let loaded: Vec<Block> = app.with_loaded_run(|run| {
        let blocks = run.blocks_of(note.id).map(|held| held.block.clone());
        blocks.collect()
    });
    if note.preview.is_some() || !loaded.iter().all(Block::is_blank) {
        return Err("the app shows a note with text its library file does not hold".to_owned());
    }
    Ok(loaded)
}

/// What is selected in `app`.
pub fn selected_in(app: &NotebookApp) -> Option<Selected> {
    let selection = app.selection()?.text();
    let end = |position: TextPosition| {
        let (number, blank) = app.with_loaded_run(|run| {
            let held = |note| run.blocks_of(note).map(|held| &held.block);
            let note = run.note_of(position.block)?;
            let number = held(note).position(|block| block.id() == position.block)?;
            Some((number, held(note).all(|block| block.text().is_empty())))
        })?;
        Some(if blank {
            SelectionEnd::InBlankNote(number)
        } else {
            SelectionEnd::InBlock(position.block, position.text_offset.get())
        })
    };
    Some(Selected {
        anchor: end(selection.anchor)?,
        head: end(selection.head)?,
    })
}

/// Every state the notebook was seen in, which Undo and Redo lead back to while nothing cut the undo history.
#[derive(Debug, Default)]
pub struct History {
    seen: Vec<Seen>,
    cut: bool,
    a_note_went_with_no_step: bool,
}

impl History {
    /// Keeps `seen` as a state a step may start or end at.
    pub fn saw(&mut self, seen: Seen) {
        if !self.was_seen(&seen) {
            self.seen.push(seen);
        }
    }

    fn was_seen(&self, reached: &Seen) -> bool {
        (self.seen.iter()).any(|seen| {
            seen.content.reads_the_same(&reached.content) && seen.selected == reached.selected
        })
    }

    /// Whether the notebook was seen holding `content`.
    pub fn held(&self, content: &Content) -> bool {
        self.seen
            .iter()
            .any(|seen| seen.content.reads_the_same(content))
    }

    /// Takes it that undo steps were let go of, so that Undo may lead to a state never seen.
    pub const fn was_cut(&mut self) {
        self.cut = true;
    }

    /// Takes it that a note went with no undo step: untouched, deleted while blank, or taken by another device. A step
    /// may have been made with the caret in it, and leads back to a caret elsewhere, so what Undo and Redo select is no
    /// longer checked.
    pub const fn note_went_with_no_step(&mut self) {
        self.a_note_went_with_no_step = true;
    }

    /// Whether every undo step is still there.
    pub const fn is_whole(&self) -> bool {
        !self.cut
    }

    /// Checks that Undo or Redo led back to a state seen before, with what was selected in it then.
    pub fn check_led_back_to(&self, reached: &Seen) -> Result<(), String> {
        if self.cut || self.was_seen(reached) {
            return Ok(());
        }
        if !self.held(&reached.content) {
            return Err("it led to a state the notebook was never in".to_owned());
        }
        if self.a_note_went_with_no_step {
            return Ok(());
        }
        let selections: Vec<_> = (self.seen.iter())
            .filter(|seen| seen.content.reads_the_same(&reached.content))
            .map(|seen| seen.selected)
            .collect();
        Err(format!(
            "it selected {:?}, but what was selected when the notebook held this was {selections:?}",
            reached.selected
        ))
    }
}

#[derive(Debug)]
struct State {
    content: Content,
    ends_a_step: bool,
}

/// The states the undo steps lead back through, the latest last, with where a step must have ended, so that an Undo
/// that takes back more than one step shows.
#[derive(Debug, Default)]
pub struct Timeline(Vec<State>);

impl Timeline {
    /// Starts again at `content`, as when the undo history was cut.
    pub fn start_at(&mut self, content: Content) {
        self.0 = vec![State {
            content,
            ends_a_step: true,
        }];
    }

    /// Takes it that the undo step under way ends here.
    pub fn step_ends(&mut self) {
        if let Some(latest) = self.0.last_mut() {
            latest.ends_a_step = true;
        }
    }

    /// Whether the latest state holds something else than `content`.
    pub fn is_changed_by(&self, content: &Content) -> bool {
        self.0
            .last()
            .is_none_or(|latest| !latest.content.reads_the_same(content))
    }

    /// Takes it that an edit left `content`. Back at an earlier state, the ones between are forgotten.
    pub fn edited_to(&mut self, content: Content) {
        if let Some(earlier) = self.place_of(&content) {
            self.0.truncate(earlier + 1);
        } else {
            self.0.push(State {
                content,
                ends_a_step: false,
            });
        }
    }

    /// Takes it that Undo led back to `content`, and checks that no step ended between it and the latest state.
    pub fn undone_to(&mut self, content: &Content) -> Result<(), String> {
        let Some(earlier) = self.place_of(content) else {
            self.start_at(content.clone());
            return Ok(());
        };
        let taken_back = &self.0[earlier + 1..];
        let before_latest = taken_back.split_last().map_or(taken_back, |(_, rest)| rest);
        let ended_between = before_latest.iter().find(|state| state.ends_a_step);
        if let Some(state) = ended_between {
            let difference = state.content.difference_from(content);
            return Err(format!(
                "it took back more than one undo step: where the latest step began, {difference}"
            ));
        }
        self.0.truncate(earlier + 1);
        self.step_ends();
        Ok(())
    }

    fn place_of(&self, content: &Content) -> Option<usize> {
        self.0
            .iter()
            .rposition(|state| state.content.reads_the_same(content))
    }
}
