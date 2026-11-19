use std::error::Error;
use std::fmt;
use std::path::PathBuf;

use notebook_editing::{LoadedRun, Patch, UndoSteps};
use notebook_model::{Block, Kind, NoteBlock, NoteId, NotebookId, Selection};
use notebook_store::{
    BlocksRequest, Direction, LaunchAnchor, LaunchRequest, LaunchedNotebook, NotePart, NoteRequest,
    NoteSummary, RequestNumber, Storage, StorageAnswer, StorageRequest, StoreError,
};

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
    Launch {
        blocks_before: u32,
        blocks_after: u32,
    },
    Blocks(BlocksRequest),
    LoadedNote(NoteRequest),
}

/// A library file, opened on the storage thread, and the blocks of its notebook that are loaded.
#[derive(Debug)]
pub struct OpenLibrary {
    storage: Storage,
    next_request_number: u64,
    awaited: Vec<(RequestNumber, AwaitedAnswer)>,
    notebook: Option<OpenNotebook>,
    loaded_blocks: Vec<NoteBlock>,
    reaches_start: bool,
    reaches_end: bool,
    removed_notes: Vec<NoteSummary>,
    failure: Option<LibraryError>,
    pub(crate) undo_steps: UndoSteps,
}

impl OpenLibrary {
    /// Asks the storage thread at the end of `storage` to open the library file at `path`, without waiting.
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
            failure: None,
            undo_steps: UndoSteps::default(),
        };
        library.send(StorageRequest::Open(path), AwaitedAnswer::Opened);
        library
    }

    /// Asks for the read at launch: the first notebook, its notes and the blocks around its viewport anchor.
    pub fn read_at_launch(&mut self, request: LaunchRequest) {
        let awaited = AwaitedAnswer::Launch {
            blocks_before: request.blocks_before,
            blocks_after: request.blocks_after,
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
    /// more at either end that is still awaited is then not taken in.
    pub fn load_note(&mut self, note: NoteId, part: NotePart) {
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
    /// selection is a caret: it stops before the first block it meets that holds either end. Since the loaded blocks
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
        let holds_an_end = |note_block: &NoteBlock| {
            kept.is_some_and(|selection| {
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
            match reply.answer {
                Ok(answer) => self.take_in(awaited, answer),
                Err(error) => self.fail(LibraryError::Store(error)),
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

    /// Applies a planned patch to the loaded blocks, and keeps the summaries of their notes in step with them: the
    /// block count, the text bytes and the heading counts, and no saved note height, since the one saved is no
    /// longer the note's.
    ///
    /// The summary of a note the patch removes is kept aside, so that a patch that puts the note back restores it to
    /// its place among the notes.
    pub fn apply(&mut self, patch: &Patch) {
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
        let Some(notebook) = self.notebook.as_mut() else {
            return;
        };
        for old in &before {
            change_summary(&mut notebook.notes, old.note, &old.block, Change::Taken);
        }
        crate::patches::move_note_summaries(&mut notebook.notes, &mut self.removed_notes, patch);
        for put in &patch.put {
            change_summary(&mut notebook.notes, put.note, &put.block, Change::Added);
        }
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
            (
                AwaitedAnswer::Launch {
                    blocks_before,
                    blocks_after,
                },
                StorageAnswer::ReadAtLaunch(launched),
            ) => self.take_in_launch(
                launched.map(|launched| *launched),
                blocks_before,
                blocks_after,
            ),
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

    fn take_in_blocks(&mut self, request: BlocksRequest, blocks: Vec<NoteBlock>) {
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

    fn take_in_loaded_note(&mut self, request: NoteRequest, blocks: Vec<NoteBlock>) {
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

#[derive(Clone, Copy, PartialEq, Eq)]
enum Change {
    Taken,
    Added,
}

fn change_summary(notes: &mut [NoteSummary], note: NoteId, block: &Block, change: Change) {
    let Some(summary) = notes.iter_mut().find(|summary| summary.id == note) else {
        return;
    };
    let counted = |count: &mut u64, by: u64| {
        *count = match change {
            Change::Taken => count.saturating_sub(by),
            Change::Added => count.saturating_add(by),
        };
    };
    counted(&mut summary.block_count, 1);
    counted(
        &mut summary.text_bytes,
        u64::try_from(block.text().len()).unwrap_or(u64::MAX),
    );
    counted(
        &mut summary.large_heading_count,
        u64::from(block.kind() == Kind::LargeHeading),
    );
    counted(
        &mut summary.small_heading_count,
        u64::from(block.kind() == Kind::SmallHeading),
    );
    summary.height = None;
}

fn whole(count: u32) -> usize {
    usize::try_from(count).unwrap_or(usize::MAX)
}
