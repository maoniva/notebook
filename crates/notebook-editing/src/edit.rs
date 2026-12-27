use std::error::Error;
use std::fmt;

use notebook_model::{
    BlockId, Formats, Fragment, Indent, Kind, NoteBlock, NoteId, OrderKey, TextOffset,
    TextPosition, TextSelection,
};

/// One change to a notebook's content, stated as data.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Edit {
    /// Replaces the text from `start` to `end` of one block with `text`, which takes exactly `formats`, and puts the
    /// caret after it. The text holds no line break: a line break is a [`Edit::SplitBlock`].
    ReplaceText {
        /// The block.
        block: BlockId,
        /// Where the replaced text starts.
        start: TextOffset,
        /// Where the replaced text ends.
        end: TextOffset,
        /// The text put in its place.
        text: String,
        /// The formats the text put in takes.
        formats: Formats,
    },
    /// Replaces the text from `start` to `end`, which may lie in different blocks and notes, with `text`, which takes
    /// exactly `formats`, and puts the caret after it. The text holds no line break.
    ///
    /// Within one note, the start's block keeps its id, kind and indent, and holds the text before `start`, then
    /// `text`, then the text after `end`; the blocks after it up to and including the end's block go. Two notes are
    /// never joined: the start's note keeps the text before `start` and then `text`, the end's note keeps the text
    /// after `end` in the end's block, and every note between goes. A note at either end that the range covers whole
    /// goes as well, except the one that takes the caret: the start's note, unless it is covered whole and the end's
    /// note is not, when `text` goes before the text after `end` instead.
    ReplaceAcross {
        /// Where the replaced text starts.
        start: TextPosition,
        /// Where the replaced text ends, at or after `start` in notebook order.
        end: TextPosition,
        /// The text put in its place.
        text: String,
        /// The formats the text put in takes.
        formats: Formats,
    },
    /// Splits a block at a text position, as Return does.
    ///
    /// The text after the position goes to a new block, `new_block`, after the block, with the same indent: a list
    /// item of the same kind for a list item, unchecked for a checkbox list item, and a body block otherwise. The
    /// caret goes to the new block's start. At the start of a block that holds text, the new block is an empty one
    /// put before it instead, and the caret stays. An empty list item is not split: it becomes a body block.
    SplitBlock {
        /// Where the block is split.
        at: TextPosition,
        /// The id of the block it makes.
        new_block: BlockId,
    },
    /// Joins a block to the one before it in its note, as Backspace at a block's start does.
    ///
    /// The block's text and formats go to the end of the block before, which keeps its id, kind and indent, and the
    /// caret goes between the two texts. When the block before is empty, it is removed instead, and the block keeps
    /// its own id, kind and indent, with the caret at its start.
    JoinBlock {
        /// The block joined to the one before.
        block: BlockId,
    },
    /// Sets a format over the text from `start` to `end`, which may lie in different blocks and notes, when `on`, and
    /// clears it there otherwise, keeping every other format. The selection stays as it was.
    SetFormat {
        /// One end of the range.
        start: TextPosition,
        /// The other end, before or after `start` in notebook order.
        end: TextPosition,
        /// The one format set or cleared.
        format: Formats,
        /// Whether the format is set, rather than cleared.
        on: bool,
    },
    /// Gives every block from `first` to `last`, in notebook order and across notes, another kind, keeping its text,
    /// formats and indent. A checkbox list item given the kind checkbox keeps whether it is checked.
    SetKind {
        /// The first block.
        first: BlockId,
        /// The last block, at or after `first`.
        last: BlockId,
        /// The new kind.
        kind: Kind,
    },
    /// Checks or unchecks every checkbox list item from `first` to `last`, in notebook order and across notes, and
    /// leaves the other blocks as they are.
    SetChecked {
        /// The first block.
        first: BlockId,
        /// The last block, at or after `first`.
        last: BlockId,
        /// Whether the checkbox list items are checked afterwards.
        checked: bool,
    },
    /// Makes every block from `first` to `last`, in notebook order and across notes, one deeper or one shallower,
    /// keeping its text, kind and formats and the selection. A list item takes its child blocks with it, and moves only
    /// when every one of them can, none going past 0 or 8. A list item that stays keeps its child blocks where they
    /// are, unless they are from `first` to `last` themselves. Any other block moves alone, unless it would go past 0
    /// or 8. Going deeper, the blocks of a note move as one when it holds a list item among them: when one of its list
    /// items cannot move, or the first of them would be more than one deeper than the block before it, or is the
    /// first block of its note, which never goes deeper, no block of that note moves, body blocks included. No other
    /// block changes.
    ChangeIndent {
        /// The first block.
        first: BlockId,
        /// The last block, at or after `first`.
        last: BlockId,
        /// Whether the blocks go one deeper or one shallower.
        step: IndentStep,
    },
    /// Puts a fragment in place of a range of text, as a paste does, with the caret after it.
    PutFragment(FragmentPut),
    /// Moves every block from `first` to `last` one place up or down in its note, in each note they lie in, keeping
    /// their ids, texts, kinds and formats and the selection. A list item among them takes its child blocks with it.
    /// What moves steps over the block beside it together with that block's child blocks: going down, the block after
    /// and its child blocks; going up, the block before with every list item it is the last child block of, up to the
    /// one at the indent of the first block moved, or the block before alone when it is the parent block of the
    /// first block moved. The blocks moved take new order keys between their new neighbours' and keep their
    /// indents. In a note where the blocks moved are already at its start or end that way, nothing moves.
    MoveBlocks {
        /// The first block.
        first: BlockId,
        /// The last block, at or after `first`.
        last: BlockId,
        /// Whether the blocks go up or down.
        direction: MoveDirection,
    },
    /// Moves a block with its child blocks to another place in its note, as dropping a dragged list item does,
    /// keeping their ids, texts, kinds and formats and the selection.
    ///
    /// The block and its child blocks land just before or just after `landing`, or stay where they are. The block
    /// takes `indent`, lowered as far as the list item rule needs where it lands and as far as keeps its deepest child
    /// block at 8 or shallower, and its child blocks keep their depth below it. The blocks moved take new order keys
    /// between their new neighbours'. No other block changes.
    MoveListItem {
        /// The block moved, a list item with its child blocks or any other block alone.
        item: BlockId,
        /// Where it lands.
        landing: Landing,
        /// The indent it asks for.
        indent: Indent,
    },
    /// Adds a note at the end of the notebook, holding one empty body block, with the caret in it.
    AddNote {
        /// The id of the note it makes.
        note: NoteId,
        /// The id of the note's block.
        block: BlockId,
    },
    /// Removes a note whose blocks are all loaded, with its blocks, as an untouched one vanishes when it is left. The
    /// inverse puts the note back where it was.
    RemoveNote {
        /// The note.
        note: NoteId,
    },
}

/// Puts a fragment in place of the text from `start` to `end`, as a paste does, with the caret after it.
///
/// The text from `start` to `end` goes first, as [`Edit::ReplaceAcross`] deletes it, so a paste over a selection
/// across notes lands in the note that keeps the caret, and never makes, splits or joins notes. A fragment of one
/// block goes into the text at the caret with its formats, and the block keeps its kind and indent. A fragment of
/// more blocks splits the block at the caret: the block keeps the text before the caret, followed by the
/// fragment's first block, and keeps its id, kind and indent, unless no text was before the caret, when it takes
/// the kind and indent of the fragment's first block. Each later block of the fragment is a new block, with its
/// kind, indent, text and formats, and the last of them is followed by the text after the caret, with the caret
/// between the two. No other block changes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FragmentPut {
    /// Where the replaced text starts.
    pub start: TextPosition,
    /// Where the replaced text ends, at or after `start` in notebook order.
    pub end: TextPosition,
    /// The fragment put in its place.
    pub fragment: Fragment,
    /// The ids of the blocks it makes, one for each block of the fragment after its first, in order.
    pub new_blocks: Vec<BlockId>,
}

/// Which way an [`Edit::ChangeIndent`] moves blocks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum IndentStep {
    /// One deeper, as indent does.
    Deeper,
    /// One shallower, as outdent does.
    Shallower,
}

impl IndentStep {
    /// The indent one step from `indent` this way, or `None` past 0 or 8.
    #[must_use]
    pub fn applied_to(self, indent: Indent) -> Option<Indent> {
        let depth = match self {
            Self::Deeper => indent.get().checked_add(1)?,
            Self::Shallower => indent.get().checked_sub(1)?,
        };
        Indent::new(depth).ok()
    }
}

/// Which way an [`Edit::MoveBlocks`] moves blocks in their note.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MoveDirection {
    /// Towards the note's start.
    Up,
    /// Towards the note's end.
    Down,
}

/// Where an [`Edit::MoveListItem`] puts the blocks it moves: next to a block of their note that does not move, or
/// where they are.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Landing {
    /// Where the blocks are, so that only their indents change.
    InPlace,
    /// Just before the block.
    Before(BlockId),
    /// Just after the block.
    After(BlockId),
}

/// The loaded blocks an edit is planned on: blocks next to each other in notebook order, crossing from note to note.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LoadedRun<'a> {
    /// The blocks, in notebook order.
    pub blocks: &'a [NoteBlock],
    /// Whether the first block is the first of the notebook.
    pub reaches_start: bool,
    /// Whether the last block is the last of the notebook.
    pub reaches_end: bool,
}

impl<'a> LoadedRun<'a> {
    /// The loaded block with the id, with its note.
    #[must_use]
    pub fn block(self, block: BlockId) -> Option<&'a NoteBlock> {
        self.blocks
            .iter()
            .find(|note_block| note_block.block.id() == block)
    }

    /// The note of the loaded block with the id.
    #[must_use]
    pub fn note_of(self, block: BlockId) -> Option<NoteId> {
        self.block(block).map(|note_block| note_block.note)
    }

    /// The loaded blocks of the note, in order.
    pub fn blocks_of(self, note: NoteId) -> impl DoubleEndedIterator<Item = &'a NoteBlock> {
        self.blocks
            .iter()
            .filter(move |note_block| note_block.note == note)
    }

    /// The first loaded block of the note.
    #[must_use]
    pub fn first_block_of(self, note: NoteId) -> Option<BlockId> {
        self.blocks_of(note)
            .next()
            .map(|note_block| note_block.block.id())
    }

    /// The first loaded block of the note of the loaded block with the id.
    #[must_use]
    pub fn first_block_beside(self, block: BlockId) -> Option<BlockId> {
        self.first_block_of(self.note_of(block)?)
    }
}

/// The change an edit produces: blocks to put, blocks to remove and the selection afterwards.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Patch {
    /// Notes to bring back or add, in notebook order, each with no block until `put` puts its blocks.
    pub put_notes: Vec<PutNote>,
    /// Blocks to put, whole, in notebook order: each replaces the block of the same id, or is added to its note at
    /// its order key.
    pub put: Vec<NoteBlock>,
    /// Blocks to remove.
    pub remove: Vec<BlockId>,
    /// Notes to remove, once `remove` has removed every block of them.
    pub remove_notes: Vec<NoteId>,
    /// The selection once the patch is applied.
    pub selection: TextSelection,
}

impl Patch {
    pub(crate) fn names_block(&self, block: BlockId) -> bool {
        self.remove.contains(&block) || self.put_of(block).is_some()
    }

    pub(crate) fn put_of(&self, block: BlockId) -> Option<&NoteBlock> {
        self.put.iter().find(|put| put.block.id() == block)
    }

    pub(crate) fn block_places(&self) -> impl Iterator<Item = (NoteId, OrderKey)> {
        (self.put.iter()).map(|put| (put.note, put.block.order_key().clone()))
    }

    /// A patch that changes no block and leaves the selection at `selection`.
    #[must_use]
    pub const fn unchanged(selection: TextSelection) -> Self {
        Self {
            put_notes: Vec::new(),
            put: Vec::new(),
            remove: Vec::new(),
            remove_notes: Vec::new(),
            selection,
        }
    }
}

/// A note a patch brings back or adds, and where it goes among the notes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PutNote {
    /// The note: as it was before the patch that removed it, or a new note, which holds no block until the patch
    /// puts its blocks.
    pub note: NoteId,
    /// Where it goes.
    pub place: NotePlace,
}

/// Where a note goes among the notes of a notebook: next to a note that is there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotePlace {
    /// Just after the note.
    After(NoteId),
    /// Just before the note.
    Before(NoteId),
    /// After every note of the notebook.
    AtEnd,
}

/// An edit planned: the patch that makes it, and the inverse patch, which restores the blocks exactly and puts back
/// the selection from before the edit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlannedEdit {
    /// The patch that makes the edit.
    pub patch: Patch,
    /// The patch that reverses it.
    pub inverse: Patch,
}

impl PlannedEdit {
    /// Whether the edit leaves every block and note exactly as it is, as replacing text with the same text in the
    /// same formats does. The selection may still move.
    #[must_use]
    pub fn changes_nothing(&self) -> bool {
        changes_nothing(&self.patch, &self.inverse)
    }
}

/// Whether `patch`, which `inverse` reverses, leaves every block and note exactly as it is.
pub fn changes_nothing(patch: &Patch, inverse: &Patch) -> bool {
    [patch, inverse].iter().all(|patch| {
        patch.remove.is_empty() && patch.put_notes.is_empty() && patch.remove_notes.is_empty()
    }) && patch.put.len() == inverse.put.len()
        && patch.put.iter().all(|put| inverse.put.contains(put))
}

/// Why an edit cannot be planned on the loaded blocks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// The block the edit names is not loaded.
    BlockNotLoaded,
    /// The edit needs a block beside the loaded ones, such as the block before the first loaded block.
    NeighbourNotLoaded,
    /// The edit joins the first block of a note, which has no block before it in its note.
    FirstBlockOfNote,
    /// A text offset of the edit is past its block's text or inside one of its characters, or a range ends before
    /// it starts.
    OffTheText,
    /// The text the edit puts in holds a line break or a NUL character.
    TextNotAllowed,
    /// The edit would leave every block as it is.
    ChangesNothing,
    /// The place the edit moves blocks to is not in their note, or is among the blocks moved.
    NoLanding,
    /// The selection is a caret, and covers nothing to lift.
    NothingSelected,
    /// The edit carries fewer or more ids for new blocks than it makes.
    NewIdsMissing,
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::BlockNotLoaded => "the block the edit names is not loaded",
            Self::NeighbourNotLoaded => "the edit needs a block that is not loaded",
            Self::FirstBlockOfNote => "the first block of a note has no block before it to join",
            Self::OffTheText => "a text offset of the edit is not on its block's text",
            Self::TextNotAllowed => "the text holds a line break or a NUL character",
            Self::ChangesNothing => "the edit changes nothing",
            Self::NoLanding => "the blocks moved would land outside their note or among themselves",
            Self::NothingSelected => "the selection is a caret",
            Self::NewIdsMissing => "the edit carries a new id for each block it makes, and no more",
        })
    }
}

impl Error for Refusal {}
