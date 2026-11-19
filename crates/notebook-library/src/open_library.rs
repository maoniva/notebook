use std::error::Error;
use std::fmt;
use std::path::PathBuf;

use notebook_editing::{LoadedRun, Patch, UndoSteps};
use notebook_model::{NoteBlock, NoteId, NotebookId, Selection, Time};
use notebook_store::{
    BlocksRequest, Direction, FingerprintedTextLayoutEnvironment, LaunchAnchor, LaunchRequest,
    LaunchedNotebook, NotePart, NoteRequest, NoteSummary, RequestNumber, SavedWindowPlace, Storage,
    StorageAnswer, StorageRequest, StoreError,
};

use crate::saving::{Saving, ViewToSave};
use crate::summaries::{AppliedPatch, change_summaries, mark_modified};

/// Why the open library stopped reading.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LibraryError {
    /// Storage refused a request.
    Store(StoreError),
    /// The storage thread ended.
    StorageEnded,
}

impl fmt::Display for LibraryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Store(error) => write!(f, "storage refused a request: {error}"),
            Self::StorageEnded => f.write_str("the storage thread ended"),
        }
    }
}

impl Error for LibraryError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Store(error) => Some(error),
            Self::StorageEnded => None,
        }
    }
}

/// The notebook the library opened at launch, apart from its blocks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OpenNotebook {
    /// The notebook.
    pub id: NotebookId,
    /// Its name.
    pub name: String,
    /// Its notes, in notebook order.
    pub notes: Vec<NoteSummary>,
    /// Where it opens. `None` when it holds no block.
    pub anchor: Option<LaunchAnchor>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AwaitedAnswer {
    Opened,
    WindowPlace,
    TextSize,
    Launch {
        blocks_before: u32,
        blocks_after: u32,
        environment: FingerprintedTextLayoutEnvironment,
    },
    Saved,
    Blocks(BlocksRequest),
    LoadedNote(NoteRequest),
}

/// A library file, opened on the storage thread, and the blocks of its notebook that are loaded.
#[derive(Debug)]
pub struct OpenLibrary {
    storage: Storage,
    next_request_number: u64,
    awaited: Vec<(RequestNumber, AwaitedAnswer)>,
    pub(crate) notebook: Option<OpenNotebook>,
    pub(crate) loaded_blocks: Vec<NoteBlock>,
    pub(crate) reaches_start: bool,
    pub(crate) reaches_end: bool,
    removed_notes: Vec<NoteSummary>,
    pub(crate) found_no_notebook: bool,
    failure: Option<LibraryError>,
    pub(crate) undo_steps: UndoSteps,
    pub(crate) saving: Saving,
    window_place_at_open: Option<SavedWindowPlace>,
}

impl OpenLibrary {
    /// Asks the storage thread at the end of `storage` to open the library file at `path` and read its text size,
    /// without waiting.
    #[must_use]
    pub fn open(storage: Storage, path: PathBuf) -> Self {
        let mut library = Self {
            storage,
            next_request_number: 1,
            awaited: Vec::new(),
            notebook: None,
            loaded_blocks: Vec::new(),
            reaches_start: false,
            reaches_end: false,
            removed_notes: Vec::new(),
            found_no_notebook: false,
            failure: None,
            undo_steps: UndoSteps::default(),
            saving: Saving::default(),
            window_place_at_open: None,
        };
        library.send(StorageRequest::Open(path), AwaitedAnswer::Opened);
        library.send(StorageRequest::ReadWindowPlace, AwaitedAnswer::WindowPlace);
        library.send(StorageRequest::ReadTextSize, AwaitedAnswer::TextSize);
        library
    }

    /// The window's place saved in the library file, which [`Self::open`] asked for right after opening it, waiting
    /// for storage to answer; `None` when none is saved or storage failed.
    pub fn window_place_at_open(&mut self) -> Option<SavedWindowPlace> {
        self.wait_for_replies();
        self.window_place_at_open
    }

    /// Notes where the window is now, to be saved with the next save when it differs from the place saved.
    pub const fn place_window(&mut self, place: SavedWindowPlace) {
        self.saving.place_window(place);
    }

    /// Asks for the read at launch: the first notebook, its notes and the blocks around its viewport anchor.
    pub fn read_at_launch(&mut self, request: LaunchRequest) {
        let awaited = AwaitedAnswer::Launch {
            blocks_before: request.blocks_before,
            blocks_after: request.blocks_after,
            environment: request.environment,
        };
        self.send(StorageRequest::ReadAtLaunch(request), awaited);
    }

    /// Asks for up to `count` more blocks at one end of the loaded blocks. Does nothing when that end is the
    /// notebook's, when a read at that end is awaited, or when no block is loaded.
    pub fn read_more(&mut self, direction: Direction, count: u32) {
        let reading_there = self.awaited.iter().any(|(_, awaited)| {
            matches!(awaited, AwaitedAnswer::Blocks(awaited) if awaited.direction == direction)
        });
        let edge = match direction {
            Direction::Forward => self.loaded_blocks.last().filter(|_| !self.reaches_end),
            Direction::Backward => self.loaded_blocks.first().filter(|_| !self.reaches_start),
        };
        let Some(from) = edge.map(|note_block| note_block.block.id()) else {
            return;
        };
        if reading_there || count == 0 {
            return;
        }
        let request = BlocksRequest {
            from,
            direction,
            count,
        };
        self.send(
            StorageRequest::ReadBlocks(request),
            AwaitedAnswer::Blocks(request),
        );
    }

    /// Asks for the blocks of `part` of `note`, which take the place of the loaded blocks when they come. A read of
    /// more at either end that is still awaited is then not taken in. Unsaved blocks are sent to be saved first, so
    /// the read finds them as they are.
    pub fn load_note(&mut self, note: NoteId, part: NotePart) {
        let unsaved_save = self
            .notebook
            .as_ref()
            .zip(self.saving.last_edit())
            .and_then(|(notebook, last_edit)| self.saving.save_to_send(notebook, None, last_edit));
        if let Some(save) = unsaved_save {
            self.send(StorageRequest::Save(Box::new(save)), AwaitedAnswer::Saved);
        }
        self.awaited
            .retain(|(_, awaited)| !matches!(awaited, AwaitedAnswer::Blocks(_)));
        let request = NoteRequest { note, part };
        self.send(
            StorageRequest::ReadNote(request),
            AwaitedAnswer::LoadedNote(request),
        );
    }

    /// Drops up to `count` loaded blocks from one end of the loaded blocks, and says how many it dropped.
    ///
    /// It keeps every block between the selection anchor and the selection head of `selection` loaded, unless the
    /// selection is a caret: it stops before the first block it meets that holds either end. It also stops before an
    /// unsaved block, so that an edit is never let go of and read back as it was stored. Since the loaded blocks
    /// are next to each other, the blocks between the two stay loaded too, and so do those between the selection and
    /// the other end. A caret's block is let go of like any other, so that the loaded blocks do not stretch from a
    /// caret to wherever the viewport goes.
    pub fn unload(
        &mut self,
        direction: Direction,
        count: usize,
        selection: Option<Selection>,
    ) -> usize {
        let kept = selection.filter(|selection| !selection.is_caret());
        let saving = &self.saving;
        let holds_an_end = |note_block: &NoteBlock| {
            saving.holds(note_block.block.id())
                || kept.is_some_and(|selection| {
                    note_block.block.id() == selection.anchor.block
                        || note_block.block.id() == selection.head.block
                })
        };
        let droppable = match direction {
            Direction::Forward => self
                .loaded_blocks
                .iter()
                .rev()
                .take_while(|note_block| !holds_an_end(note_block))
                .count(),
            Direction::Backward => self
                .loaded_blocks
                .iter()
                .take_while(|note_block| !holds_an_end(note_block))
                .count(),
        };
        let count = count.min(droppable);
        if count == 0 {
            return 0;
        }
        match direction {
            Direction::Forward => {
                self.loaded_blocks
                    .truncate(self.loaded_blocks.len() - count);
                self.reaches_end = false;
            }
            Direction::Backward => {
                self.loaded_blocks.drain(..count);
                self.reaches_start = false;
            }
        }
        count
    }

    /// Waits for the reply to every request sent, and takes each in.
    pub fn wait_for_replies(&mut self) {
        while !self.awaited.is_empty() {
            let Some(reply) = self.storage.wait_for_reply() else {
                self.fail(LibraryError::StorageEnded);
                return;
            };
            let Some(place) = self
                .awaited
                .iter()
                .position(|(number, _)| *number == reply.request_number)
            else {
                continue;
            };
            let (_, awaited) = self.awaited.remove(place);
            match (awaited, reply.answer) {
                (AwaitedAnswer::Saved, answer) => self.saving.take_in_answer(&answer),
                (awaited, Ok(answer)) => self.take_in(awaited, answer),
                (_, Err(error)) => self.fail(LibraryError::Store(error)),
            }
        }
    }

    /// Whether a request is waiting for its reply.
    #[must_use]
    pub const fn is_waiting(&self) -> bool {
        !self.awaited.is_empty()
    }

    /// The notebook read at launch, once its reply is taken in.
    #[must_use]
    pub const fn notebook(&self) -> Option<&OpenNotebook> {
        self.notebook.as_ref()
    }

    /// The loaded blocks, next to each other in notebook order.
    #[must_use]
    pub fn loaded_blocks(&self) -> &[NoteBlock] {
        &self.loaded_blocks
    }

    /// The loaded blocks as an edit is planned on them.
    #[must_use]
    pub fn loaded_run(&self) -> LoadedRun<'_> {
        LoadedRun {
            blocks: &self.loaded_blocks,
            reaches_start: self.reaches_start,
            reaches_end: self.reaches_end,
        }
    }

    /// Applies a planned patch made at `time` to the loaded blocks, and keeps the summaries of their notes in step
    /// with them: the block count, the text bytes and the heading counts, no saved note height, since the one saved
    /// is no longer the note's, and `time` as when the note was modified. The blocks and notes it changes, puts or
    /// removes are unsaved until a save is answered.
    ///
    /// The summary of a note the patch removes is kept aside, so that a patch that puts the note back restores it to
    /// its place among the notes.
    pub fn apply(&mut self, patch: &Patch, time: Time) {
        let before: Vec<NoteBlock> = self
            .loaded_blocks
            .iter()
            .filter(|note_block| {
                let id = note_block.block.id();
                patch.remove.contains(&id) || patch.put.iter().any(|put| put.block.id() == id)
            })
            .cloned()
            .collect();
        crate::apply_patch(&mut self.loaded_blocks, patch);
        let removed: Vec<NoteBlock> = before
            .iter()
            .filter(|old| patch.remove.contains(&old.block.id()))
            .cloned()
            .collect();
        self.saving.note_edit(patch, &removed, time);
        if let Some(notebook) = self.notebook.as_mut() {
            let applied = AppliedPatch {
                patch,
                before: &before,
                time,
            };
            change_summaries(&mut notebook.notes, &mut self.removed_notes, &applied);
            mark_modified(&mut notebook.notes, patch, &before, time);
        }
    }

    /// When the unsaved blocks and text size are next due to be saved: a short delay after the last edit or change of
    /// the text size, or later when storage refused the last save and it waits to be tried again. `None` when nothing
    /// is unsaved.
    #[must_use]
    pub fn save_due(&self) -> Option<Time> {
        self.saving.due()
    }

    /// Saves at `now` what is unsaved, with what `view` holds that is not saved yet, and waits for storage to answer.
    /// Says whether a save was sent. A save storage refuses leaves the blocks unsaved, to be tried again later.
    pub fn save(&mut self, view: Option<ViewToSave>, now: Time) -> bool {
        let Some(notebook) = self.notebook.as_ref() else {
            return false;
        };
        let Some(save) = self.saving.save_to_send(notebook, view, now) else {
            return false;
        };
        self.send(StorageRequest::Save(Box::new(save)), AwaitedAnswer::Saved);
        self.wait_for_replies();
        true
    }

    /// The text size the person chose on this device, in whole pixels: the one changed last, saved or not, or the
    /// one read from the library file when it opened. `None` until that read is taken in, and when the person never
    /// changed it.
    #[must_use]
    pub fn text_size(&self) -> Option<u32> {
        self.saving.text_size()
    }

    /// Records that the person chose `text_size` at `time`, to be saved a short delay after, as an edit is.
    pub const fn change_text_size(&mut self, text_size: u32, time: Time) {
        self.saving.note_text_size(text_size, time);
    }

    /// Whether the first loaded block is the first of the notebook.
    #[must_use]
    pub const fn reaches_start(&self) -> bool {
        self.reaches_start
    }

    /// Whether the last loaded block is the last of the notebook.
    #[must_use]
    pub const fn reaches_end(&self) -> bool {
        self.reaches_end
    }

    /// Why the library stopped, if storage refused a request or ended. Nothing more is sent after a failure.
    #[must_use]
    pub const fn failure(&self) -> Option<&LibraryError> {
        self.failure.as_ref()
    }

    fn send(&mut self, request: StorageRequest, awaited: AwaitedAnswer) {
        if self.failure.is_some() {
            return;
        }
        let number = RequestNumber(self.next_request_number);
        self.next_request_number += 1;
        match self.storage.send(number, request) {
            Ok(()) => self.awaited.push((number, awaited)),
            Err(_ended) => self.fail(LibraryError::StorageEnded),
        }
    }

    fn fail(&mut self, error: LibraryError) {
        self.failure.get_or_insert(error);
        self.awaited.clear();
    }

    fn take_in(&mut self, awaited: AwaitedAnswer, answer: StorageAnswer) {
        match (awaited, answer) {
            (AwaitedAnswer::Opened, StorageAnswer::Opened) => {}
            (AwaitedAnswer::WindowPlace, StorageAnswer::WindowPlace(place)) => {
                self.window_place_at_open = place;
                self.saving.take_in_window_place(place);
            }
            (AwaitedAnswer::TextSize, StorageAnswer::TextSize(text_size)) => {
                self.saving.take_in_saved_text_size(text_size);
            }
            (
                AwaitedAnswer::Launch {
                    blocks_before,
                    blocks_after,
                    environment,
                },
                StorageAnswer::ReadAtLaunch(launched),
            ) => {
                self.take_in_launch(
                    launched.map(|launched| *launched),
                    blocks_before,
                    blocks_after,
                );
                if let Some(notebook) = self.notebook.as_ref() {
                    self.saving.take_in_launch(notebook, Some(environment));
                }
            }
            (AwaitedAnswer::Blocks(request), StorageAnswer::Blocks(blocks)) => {
                self.take_in_blocks(request, blocks);
            }
            (AwaitedAnswer::LoadedNote(request), StorageAnswer::Blocks(blocks)) => {
                self.take_in_loaded_note(request, blocks);
            }
            (_, answer) => unreachable!("storage answered {answer:?} to {awaited:?}"),
        }
    }

    fn take_in_launch(
        &mut self,
        launched: Option<LaunchedNotebook>,
        blocks_before: u32,
        blocks_after: u32,
    ) {
        let Some(launched) = launched else {
            self.found_no_notebook = true;
            return;
        };
        let anchor_place = launched.anchor.and_then(|anchor| {
            launched
                .blocks
                .iter()
                .position(|note_block| note_block.block.id() == anchor.block)
        });
        let read_before = anchor_place.unwrap_or(0);
        let read_after = launched.blocks.len() - read_before;
        self.reaches_start = read_before < whole(blocks_before);
        self.reaches_end = read_after < whole(blocks_after);
        self.loaded_blocks = launched.blocks;
        self.notebook = Some(OpenNotebook {
            id: launched.id,
            name: launched.name,
            notes: launched.notes,
            anchor: launched.anchor,
        });
    }

    fn take_in_blocks(&mut self, request: BlocksRequest, mut blocks: Vec<NoteBlock>) {
        self.saving.put_over_stored(&mut blocks);
        let reaches = blocks.len() < whole(request.count);
        let from = Some(request.from);
        match request.direction {
            Direction::Forward => {
                if self.loaded_blocks.last().map(|edge| edge.block.id()) == from {
                    self.loaded_blocks.extend(blocks);
                    self.reaches_end = reaches;
                }
            }
            Direction::Backward => {
                if self.loaded_blocks.first().map(|edge| edge.block.id()) == from {
                    self.loaded_blocks.splice(..0, blocks);
                    self.reaches_start = reaches;
                }
            }
        }
    }

    fn take_in_loaded_note(&mut self, request: NoteRequest, mut blocks: Vec<NoteBlock>) {
        self.saving.put_over_stored(&mut blocks);
        let notes = self
            .notebook
            .as_ref()
            .map_or(&[][..], |notebook| &notebook.notes);
        let is_first = notes.first().map(|first| first.id) == Some(request.note);
        let is_last = notes.last().map(|last| last.id) == Some(request.note);
        let (from_start, to_end) = match request.part {
            NotePart::First(count) => (true, blocks.len() < whole(count)),
            NotePart::Last(count) => (blocks.len() < whole(count), true),
            NotePart::Whole => (true, true),
        };
        self.reaches_start = is_first && from_start;
        self.reaches_end = is_last && to_end;
        self.loaded_blocks = blocks;
    }
}

fn whole(count: u32) -> usize {
    usize::try_from(count).unwrap_or(usize::MAX)
}
