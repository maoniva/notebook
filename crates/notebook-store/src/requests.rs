use std::ops::Range;
use std::path::PathBuf;

use notebook_model::{
    BlockId, ListNumbering, NoteDates, NoteId, NoteOrder, NotebookId, TextOffset, Time,
};

use crate::remote_change::{RemoteChange, RemoteChangeWritten};

/// A text layout environment, as storage names it: the width given to text and the text size, with a fingerprint from
/// `text-layout` that changes whenever its fonts or line breaking change.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct FingerprintedTextLayoutEnvironment {
    /// The width given to text, in whole pixels.
    pub text_width: u32,
    /// The text size, in whole pixels.
    pub text_size: u32,
    /// The fingerprint of the fonts and the line breaking.
    pub layout_fingerprint: [u8; 8],
}

/// The read at launch, and the read that opens another notebook: every notebook, the one to open, its notes and one
/// screen of blocks around its viewport anchor.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LaunchRequest {
    /// The notebook to open, or `None` at launch for the one this device was last in, or the first by name when it
    /// kept none.
    pub notebook: Option<NotebookId>,
    /// The note order to read the notes in, or `None` at launch for the one this device kept, or written when it
    /// kept none.
    pub note_order: Option<NoteOrder>,
    /// The text layout environment the launch lays out in.
    pub environment: FingerprintedTextLayoutEnvironment,
    /// How many blocks to read before the anchor's block.
    pub blocks_before: u32,
    /// How many blocks to read from the anchor's block on, the anchor's block included.
    pub blocks_after: u32,
    /// The time of the launch.
    pub now: Time,
}

/// Which way to read blocks in notebook order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    /// Towards the end of the notebook.
    Forward,
    /// Towards the start of the notebook.
    Backward,
}

/// A read of the blocks beside a block, crossing from note to note in notebook order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BlocksRequest {
    /// The block to read from. It is not itself read.
    pub from: BlockId,
    /// Which way to read.
    pub direction: Direction,
    /// The most blocks to read.
    pub count: u32,
    /// The note order to cross from note to note in.
    pub note_order: NoteOrder,
}

/// Which blocks of a note to read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotePart {
    /// Up to this many of its first blocks.
    First(u32),
    /// Up to this many of its last blocks.
    Last(u32),
    /// Every block of the note.
    Whole,
}

/// A read that starts at a note rather than at a block, and stays inside it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NoteRequest {
    /// The note to read.
    pub note: NoteId,
    /// Which of its blocks to read.
    pub part: NotePart,
}

/// A read of the blocks around a place in a note, given by the order of a block in it, crossing from note to note in
/// notebook order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlaceRequest {
    /// The note the place is in.
    pub note: NoteId,
    /// How many of the note's blocks come before the block at the place. An order past the note's last block means
    /// its last block.
    pub order: u64,
    /// How many blocks to read before the block at the place.
    pub blocks_before: u32,
    /// How many blocks to read from the block at the place on, that block included.
    pub blocks_after: u32,
    /// The note order to cross from note to note in.
    pub note_order: NoteOrder,
}

/// The blocks read around a place.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BlocksAround {
    /// The blocks, in notebook order.
    pub blocks: Vec<NoteBlock>,
    /// Where the block at the place is among them.
    pub place_index: usize,
    /// The list numbering in force before the first of them, counted from the blocks above it in its note.
    pub list_numbering: ListNumbering,
}

/// The blocks a read of the blocks beside a block, or of a note, gives.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BlocksRead {
    /// The blocks, in notebook order.
    pub blocks: Vec<NoteBlock>,
    /// The list numbering in force before the first of them, counted from the blocks above it in its note, when
    /// that block takes the place of the first loaded block: for a read backward or of a note. `None` for a read
    /// forward, whose blocks join the loaded blocks at their end.
    pub list_numbering: Option<ListNumbering>,
}

pub use notebook_model::NoteBlock;

/// One note as the launch read gives it: enough to know its note height without reading its blocks, and what its
/// note list row shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NoteSummary {
    /// The note.
    pub id: NoteId,
    /// When a person began it.
    pub created: Time,
    /// When a person last changed it.
    pub modified: Time,
    /// The day a person says it was written, as days since the Unix epoch, when a person set one.
    pub written: Option<i32>,
    /// How many blocks it holds.
    pub block_count: u64,
    /// The total length in UTF-8 bytes of its block texts.
    pub text_bytes: u64,
    /// How many of its blocks are large headings.
    pub large_heading_count: u64,
    /// How many of its blocks are small headings.
    pub small_heading_count: u64,
    /// Its saved note height in the launch's text layout environment, when one is saved.
    pub height: Option<u32>,
    /// Its note preview, or `None` for a blank note.
    pub preview: Option<String>,
}

impl NoteSummary {
    /// What places it in each note order.
    #[must_use]
    pub const fn dates(&self) -> NoteDates {
        NoteDates {
            id: self.id,
            created: self.created,
            modified: self.modified,
            written: self.written,
        }
    }
}

/// The viewport anchor a notebook opens at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LaunchAnchor {
    /// The note of the anchor's block.
    pub note: NoteId,
    /// The anchor's block.
    pub block: BlockId,
    /// How far the block's top sits below the top of the viewport. `None` when nothing was saved, and the block
    /// goes at the bottom of the viewport.
    pub distance_below_viewport_top: Option<i32>,
    /// The height of the blocks before the anchor's block in its note, when it was saved in the launch's text
    /// layout environment.
    pub height_above_in_note: Option<u32>,
}

/// One notebook as the notebook switcher lists it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotebookSummary {
    /// The notebook.
    pub id: NotebookId,
    /// Its name.
    pub name: String,
    /// How many notes it holds that are not deleted.
    pub note_count: u64,
}

/// What the launch read found in a library that holds a notebook.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LaunchedNotebook {
    /// Every notebook of the library, by name without regard to case.
    pub notebooks: Vec<NotebookSummary>,
    /// The notebook.
    pub id: NotebookId,
    /// Its name.
    pub name: String,
    /// The note order its notes and blocks were read in.
    pub note_order: NoteOrder,
    /// Its notes, in notebook order.
    pub notes: Vec<NoteSummary>,
    /// Where it opens. `None` when it holds no block.
    pub viewport_anchor: Option<LaunchAnchor>,
    /// The blocks around the anchor, in notebook order.
    pub blocks: Vec<NoteBlock>,
    /// The list numbering in force before the first of `blocks`, counted from the blocks above it in its note.
    pub list_numbering: ListNumbering,
}

/// A notebook to write.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotebookToPut {
    /// The notebook.
    pub id: NotebookId,
    /// Its name.
    pub name: String,
    /// When it was made. A put of a notebook the file holds keeps the time it was made with.
    pub created: Time,
}

/// A note to write, without its blocks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NoteToPut {
    /// The note.
    pub id: NoteId,
    /// The notebook it is in, written in the same save or before.
    pub notebook: NotebookId,
    /// When a person began it.
    pub created: Time,
    /// When a person last changed it.
    pub modified: Time,
    /// The day a person says it was written, as days since the Unix epoch, when a person set one.
    pub written: Option<i32>,
    /// When it was moved to Recently Deleted, or `None` for a note in its notebook. A put sets and clears it, so the
    /// same put deletes a note and restores it.
    pub deleted: Option<Time>,
}

/// A note in Recently Deleted, as the read of a notebook's deleted notes gives it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeletedNote {
    /// The note as a notebook's read gives it, with no saved note height.
    pub summary: NoteSummary,
    /// When it was moved to Recently Deleted.
    pub deleted: Time,
}

/// A note height to save.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NoteHeight {
    /// The note.
    pub note: NoteId,
    /// Its exact note height, in whole pixels.
    pub height: u32,
}

/// A viewport anchor to save for a notebook.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ViewportAnchorToSave {
    /// The notebook.
    pub notebook: NotebookId,
    /// The anchor's block.
    pub block: BlockId,
    /// How far the block's top sits below the top of the viewport, in whole pixels.
    pub distance_below_viewport_top: i32,
    /// The exact height of the blocks before it in its note, in the save's text layout environment.
    pub height_above_in_note: Option<u32>,
}

/// The window's place on this device, as the library file keeps it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SavedWindowPlace {
    /// The width of the window's inside, in whole pixels.
    pub width: u32,
    /// The height of the window's inside, in whole pixels.
    pub height: u32,
    /// Where the top left corner of the window's frame is, in the platform's screen coordinates, as `x` and `y`;
    /// `None` where the platform does not tell a program.
    pub position: Option<(i32, i32)>,
    /// Whether the window was maximised.
    pub maximised: bool,
}

/// One sidebar as the device last had it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SavedSidebar {
    /// Whether it was open.
    pub open: bool,
    /// Its width, in whole pixels.
    pub width: u32,
}

/// What a person chose in the sidebars on this device, which is theirs and not content, so it never syncs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SavedChoices {
    /// Whether the info sidebar's dates read as relative, as "3 days ago", rather than in full.
    pub dates_read_as_relative: bool,
    /// The notebook the person was last in, which opens at the next launch; `None` for the first by name.
    pub current_notebook: Option<NotebookId>,
    /// The note order the notebook view and the note list show.
    pub note_order: NoteOrder,
}

/// The sidebars as the device last had them, beside the notebook view on the desktop: each `None` until the person
/// first opens, closes or resizes it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SavedSidebars {
    /// The notes sidebar.
    pub notes: Option<SavedSidebar>,
    /// The info sidebar.
    pub info: Option<SavedSidebar>,
}

/// The text layout environment a save's heights were measured in, and when the save was made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MeasuredEnvironment {
    /// The text layout environment.
    pub environment: FingerprintedTextLayoutEnvironment,
    /// When the save was made, which becomes the environment's last use.
    pub used_at: Time,
}

/// Everything one save writes, in one transaction.
///
/// Heights are measured in `environment`, which the save adds when the library file lacks it. With no environment
/// no height is saved.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Save {
    /// Notebooks to write.
    pub notebooks: Vec<NotebookToPut>,
    /// Notebooks to remove, with their notes, deleted ones too, and their blocks.
    pub notebooks_to_remove: Vec<NotebookId>,
    /// Notes to write.
    pub notes: Vec<NoteToPut>,
    /// Notes to remove, with their blocks.
    pub notes_to_remove: Vec<NoteId>,
    /// Blocks to write.
    pub blocks: Vec<NoteBlock>,
    /// Blocks to remove.
    pub blocks_to_remove: Vec<BlockId>,
    /// The text layout environment the heights were measured in.
    pub environment: Option<MeasuredEnvironment>,
    /// Exact note heights.
    pub note_heights: Vec<NoteHeight>,
    /// The viewport anchor, when it moved.
    pub viewport_anchor: Option<ViewportAnchorToSave>,
    /// The window's place, when it changed.
    pub window_place: Option<SavedWindowPlace>,
    /// The text size the person chose on this device, in whole pixels, when it changed.
    pub text_size: Option<u32>,
    /// The sidebars, when they changed.
    pub sidebars: Option<SavedSidebars>,
    /// What the person chose in the sidebars, when it changed.
    pub choices: Option<SavedChoices>,
}

/// A search of one notebook's notes for the words a person typed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchRequest {
    /// What the person typed. Each word in it is matched as the start of a word.
    pub text: String,
    /// The notebook to search.
    pub notebook: NotebookId,
    /// The note order to give the hits in.
    pub note_order: NoteOrder,
}

/// One note a search found: a note that holds every word typed, in any of its blocks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchHit {
    /// The note.
    pub note: NoteId,
    /// The first of its blocks that holds any of the words.
    pub block: BlockId,
    /// That block's text.
    pub text: String,
    /// How many of the note's blocks come before that block.
    pub order: u64,
    /// Its found words, as ranges of that text, in order. Empty when they cannot be told apart from the text.
    pub found_words: Vec<Range<TextOffset>>,
}

/// A request to the storage thread.
#[derive(Debug)]
pub enum StorageRequest {
    /// Open the library file at the path, making it when it does not exist.
    Open(PathBuf),
    /// Open the library file at the path only to read it, changing nothing in it. A file that is not already a
    /// library of [`LIBRARY_FILE_VERSION`](crate::LIBRARY_FILE_VERSION), with each file part at its version, is
    /// refused. Requests and part work that write to it then fail.
    OpenToRead(PathBuf),
    /// Read the window's place on this device.
    ReadWindowPlace,
    /// Read the text size the person chose on this device.
    ReadTextSize,
    /// Read the sidebars as this device last had them.
    ReadSidebars,
    /// Read what the person chose in the sidebars on this device.
    ReadChoices,
    /// The read at launch.
    ReadAtLaunch(LaunchRequest),
    /// Read the blocks beside a block.
    ReadBlocks(BlocksRequest),
    /// Read blocks of one note.
    ReadNote(NoteRequest),
    /// Read the blocks around a place in a note.
    ReadAround(PlaceRequest),
    /// Read the notes of a notebook that are in Recently Deleted.
    ReadDeletedNotes(NotebookId),
    /// Search a notebook's notes.
    Search(SearchRequest),
    /// Write a save.
    Save(Box<Save>),
    /// Write what another device changed, with the sync engine's receipt, in one transaction.
    ApplyRemoteChange(Box<RemoteChange>),
    /// Close the library file and end the storage thread.
    Close,
}

/// What the storage thread did with a request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StorageAnswer {
    /// The library file is open.
    Opened,
    /// The window's place, or `None` when none is saved.
    WindowPlace(Option<SavedWindowPlace>),
    /// The text size the person chose on this device, in whole pixels. `None` when they never changed it.
    TextSize(Option<u32>),
    /// The sidebars as this device last had them.
    Sidebars(SavedSidebars),
    /// What the person chose in the sidebars on this device, or `None` when they never changed any of it.
    Choices(Option<SavedChoices>),
    /// The read at launch. `None` when the library holds no notebook.
    ReadAtLaunch(Option<Box<LaunchedNotebook>>),
    /// The blocks read.
    Blocks(BlocksRead),
    /// The blocks read around a place.
    BlocksAround(BlocksAround),
    /// A notebook's notes in Recently Deleted, the one deleted longest ago first.
    DeletedNotes(Vec<DeletedNote>),
    /// The notes a search found, in the note order.
    SearchHits(Vec<SearchHit>),
    /// The save is written.
    Saved,
    /// What was written of a remote change and what was refused.
    RemoteChangeWritten(Box<RemoteChangeWritten>),
    /// The library file is closed and the storage thread has ended.
    Closed,
}
