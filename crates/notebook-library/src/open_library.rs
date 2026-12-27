use std::collections::HashSet;
use std::error::Error;
use std::fmt;
use std::path::PathBuf;

use notebook_editing::{LoadedRun, Patch, UndoSteps};
use notebook_model::{
    BlockId, ListNumbering, NoteBlock, NoteOrder, NotebookId, StoredSettings, Time,
};
use notebook_settings::Settings;
use notebook_store::{
    BlocksRequest, Direction, FingerprintedTextLayoutEnvironment, LaunchAnchor, LaunchRequest,
    NoteRequest, NoteSummary, PlaceRequest, ReplyWake, RequestNumber, Storage, StorageRequest,
    StoreError,
};

use crate::loaded_blocks::LoadedBlocks;
use crate::saving::{SaveRequest, Saving, ViewToSave};
use crate::search::Searching;
use crate::summaries::{AppliedPatch, change_summaries, follow_previews, mark_modified};
use crate::taking_in::StoredPast;
use crate::untouched_notes::UntouchedNotes;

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
    pub viewport_anchor: Option<LaunchAnchor>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AwaitedAnswer {
    Opened,
    WindowPlace,
    Settings,
    Sidebars,
    Choices,
    LastInUse,
    Launch {
        blocks_before: u32,
        blocks_after: u32,
        environment: FingerprintedTextLayoutEnvironment,
    },
    Saved,
    DeletedNotes,
    WholeNote,
    Blocks(BlocksRequest),
    LoadedNote(NoteRequest),
    Around(PlaceRequest, NotesSinceSent),
    RemoteChange,
    Search(u64),
}

/// Whether notes moved in the note order since a read that crosses from note to note was sent, so that it walked an
/// order the library no longer holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotesSinceSent {
    Unmoved,
    Moved,
}

impl AwaitedAnswer {
    pub const fn brings_blocks(&self) -> bool {
        match self {
            Self::Opened
            | Self::WindowPlace
            | Self::Settings
            | Self::Sidebars
            | Self::Choices
            | Self::LastInUse
            | Self::Search(_)
            | Self::Saved
            | Self::DeletedNotes
            | Self::WholeNote
            | Self::RemoteChange => false,
            Self::Launch { .. } | Self::Blocks(_) | Self::LoadedNote(_) | Self::Around(..) => true,
        }
    }
}

/// A library file, opened on the storage thread, and the blocks of its notebook that are loaded.
#[derive(Debug)]
pub struct OpenLibrary {
    storage: Storage,
    next_request_number: u64,
    pub(crate) awaited: Vec<(RequestNumber, AwaitedAnswer)>,
    pub(crate) notebook: Option<OpenNotebook>,
    pub(crate) notebooks: Vec<notebook_store::NotebookSummary>,
    pub(crate) loaded_blocks: LoadedBlocks,
    pub(crate) list_numbering_before_loaded: ListNumbering,
    pub(crate) reaches_start: bool,
    pub(crate) reaches_end: bool,
    pub(crate) stored_past_start: Option<StoredPast>,
    pub(crate) stored_past_end: Option<StoredPast>,
    pub(crate) removed_notes: Vec<NoteSummary>,
    pub(crate) untouched_notes: UntouchedNotes,
    pub(crate) deleted_notes: Option<Vec<notebook_store::DeletedNote>>,
    pub(crate) notes_deleted_by_steps: Vec<NoteSummary>,
    pub(crate) whole_note: Option<Vec<NoteBlock>>,
    pub(crate) block_at_place: Option<BlockId>,
    pub(crate) found_no_notebook: bool,
    failure: Option<LibraryError>,
    pub(crate) undo_steps: UndoSteps,
    pub(crate) saving: Saving,
    pub(crate) note_order: NoteOrder,
    pub(crate) wanted_note_order: NoteOrder,
    pub(crate) remote_written: Option<crate::remote_changes::RemoteChangeAnswer>,
    pub(crate) searching: Searching,
    pub(crate) stored_settings: Option<StoredSettings>,
    pub(crate) settings: Option<Settings>,
}

impl OpenLibrary {
    /// Asks the storage thread at the end of `storage` to open the library file at `path` and read the window's place,
    /// the settings, the sidebars, the person's choices in them and when the library was last in use, without waiting.
    #[must_use]
    pub fn open(storage: Storage, path: PathBuf) -> Self {
        let mut library = Self {
            storage,
            next_request_number: 1,
            awaited: Vec::new(),
            notebook: None,
            notebooks: Vec::new(),
            loaded_blocks: LoadedBlocks::default(),
            list_numbering_before_loaded: ListNumbering::default(),
            reaches_start: false,
            reaches_end: false,
            stored_past_start: None,
            stored_past_end: None,
            removed_notes: Vec::new(),
            untouched_notes: UntouchedNotes::default(),
            deleted_notes: None,
            notes_deleted_by_steps: Vec::new(),
            whole_note: None,
            block_at_place: None,
            found_no_notebook: false,
            failure: None,
            undo_steps: UndoSteps::default(),
            saving: Saving::default(),
            note_order: NoteOrder::Written,
            wanted_note_order: NoteOrder::Written,
            remote_written: None,
            searching: Searching::default(),
            stored_settings: None,
            settings: None,
        };
        library.send(StorageRequest::Open(path), AwaitedAnswer::Opened);
        library.send(StorageRequest::ReadWindowPlace, AwaitedAnswer::WindowPlace);
        library.send(StorageRequest::ReadSettings, AwaitedAnswer::Settings);
        library.send(StorageRequest::ReadSidebars, AwaitedAnswer::Sidebars);
        library.send(StorageRequest::ReadChoices, AwaitedAnswer::Choices);
        library.send(StorageRequest::ReadLastInUse, AwaitedAnswer::LastInUse);
        library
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
    ///
    /// It reads on from the loaded block at that end, or from the last removed block storage gave past it until a save
    /// that removes that one is sent. From an untouched note's block, which storage never holds, it reads from the
    /// nearest saved note that way; with none, that end is the notebook's. It saves first only when what it reads from
    /// is unsaved and not removed, so a caller that took a note out or put one back saves first.
    pub fn read_more(&mut self, direction: Direction, count: u32) {
        let Some(from) = self.next_read_from(direction) else {
            return;
        };
        if self.is_reading_more(direction) || count == 0 {
            return;
        }
        let request = BlocksRequest {
            from,
            direction,
            count,
            note_order: self.note_order,
        };
        if let Some(untouched) = self.untouched_notes.note_of(from) {
            self.read_more_beside_untouched(untouched, request);
            return;
        }
        if self.saving.holds(from) && !self.saving.removes(from) {
            self.send_unsaved_save();
        }
        self.send(
            StorageRequest::ReadBlocks(request),
            AwaitedAnswer::Blocks(request),
        );
    }

    /// Drops up to `count` loaded blocks from one end of the loaded blocks, and says how many it dropped.
    ///
    /// It stops before the first block it meets that is one of `kept`, and before an unsaved block, so that an edit
    /// is never let go of and read back as it was stored. Since the loaded blocks are next to each other, the blocks
    /// between the two stay loaded too, and so do those between a kept block and the other end.
    pub fn unload(&mut self, direction: Direction, count: usize, kept: &[BlockId]) -> usize {
        let saving = &self.saving;
        let holds_an_end = |note_block: &NoteBlock| {
            saving.holds(note_block.block.id()) || kept.contains(&note_block.block.id())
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
        *self.stored_past_mut(direction) = None;
        match direction {
            Direction::Forward => {
                let kept = self.loaded_blocks.len() - count;
                self.loaded_blocks.truncate(kept);
                self.reaches_end = false;
            }
            Direction::Backward => {
                for let_go in self.loaded_blocks.drain(..count) {
                    self.list_numbering_before_loaded
                        .number(let_go.note, &let_go.block);
                }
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
            self.take_in_reply(reply);
        }
    }

    /// Takes in every reply that has come, without waiting for any, and says whether one of them brought blocks.
    pub fn take_in_ready_replies(&mut self) -> bool {
        let mut brought_blocks = false;
        while !self.awaited.is_empty() {
            let Some(reply) = self.storage.try_reply() else {
                break;
            };
            brought_blocks |= self.take_in_reply(reply);
        }
        brought_blocks
    }

    /// Calls `wake`, from the storage thread, each time a reply is ready, so that the caller can take it in without
    /// waiting.
    pub fn wake_on_reply(&self, wake: ReplyWake) {
        self.storage.wake_on_reply(wake);
    }

    /// Whether the read at launch is taken in, or can no longer come.
    #[must_use]
    pub fn launch_read_is_in(&self) -> bool {
        !self
            .awaited
            .iter()
            .any(|(_, awaited)| matches!(awaited, AwaitedAnswer::Launch { .. }))
    }

    /// Whether a read of more blocks at the `direction` end of the loaded blocks is awaited.
    #[must_use]
    pub fn is_reading_more(&self, direction: Direction) -> bool {
        self.awaited.iter().any(|(_, awaited)| {
            matches!(awaited, AwaitedAnswer::Blocks(awaited) if awaited.direction == direction)
        })
    }

    /// Whether a read whose blocks take the place of the loaded blocks is awaited: of a note, or around a place.
    #[must_use]
    pub fn is_loading_in_place(&self) -> bool {
        self.awaited.iter().any(|(_, awaited)| {
            matches!(
                awaited,
                AwaitedAnswer::LoadedNote(_) | AwaitedAnswer::Around(..)
            )
        })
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

    /// The list numbering in force before the first loaded block, counted from the blocks above it in its note
    /// whether or not they are loaded, so that numbering the loaded blocks from it gives each numbered item its
    /// number in its list.
    #[must_use]
    pub const fn list_numbering_before_loaded(&self) -> &ListNumbering {
        &self.list_numbering_before_loaded
    }

    /// Where the loaded block `block` is among the loaded blocks, or `None` when it is not loaded.
    #[must_use]
    pub fn place_of(&self, block: BlockId) -> Option<usize> {
        NoteBlock::place_in(&self.loaded_blocks, block)
    }

    /// The loaded block `block` with its note, or `None` when it is not loaded.
    #[must_use]
    pub fn loaded_note_block(&self, block: BlockId) -> Option<&NoteBlock> {
        self.loaded_blocks
            .iter()
            .find(|note_block| note_block.block.id() == block)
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
    /// with them: the block count, the text bytes, the heading counts and the note preview, no saved note height, since the one saved
    /// is no longer the note's, and `time` as when the note was modified. The blocks and notes it changes, puts or
    /// removes are unsaved until a save is answered, but for those of an untouched note, which no save holds.
    ///
    /// The summary of a note the patch removes is kept aside, so that a patch that puts the note back restores it to
    /// its place among the notes.
    pub fn apply(&mut self, patch: &Patch, time: Time) {
        let removed_ids: HashSet<BlockId> = patch.remove.iter().copied().collect();
        let put_ids: HashSet<BlockId> = patch.put.iter().map(|put| put.block.id()).collect();
        let before: Vec<NoteBlock> = self
            .loaded_blocks
            .iter()
            .filter(|note_block| {
                let id = note_block.block.id();
                removed_ids.contains(&id) || put_ids.contains(&id)
            })
            .cloned()
            .collect();
        notebook_editing::apply_patch(&mut self.loaded_blocks, patch);
        let removed: Vec<NoteBlock> = before
            .iter()
            .filter(|old| removed_ids.contains(&old.block.id()))
            .cloned()
            .collect();
        self.follow_untouched_notes(patch, &before, time);
        self.saving
            .keep_edit(patch, &removed, &self.untouched_notes, time);
        if let Some(notebook) = self.notebook.as_mut() {
            let applied = AppliedPatch {
                patch,
                before: &before,
                time,
            };
            change_summaries(&mut notebook.notes, &mut self.removed_notes, &applied);
            mark_modified(&mut notebook.notes, patch, &before, time);
            let run = LoadedRun {
                blocks: &self.loaded_blocks,
                reaches_start: self.reaches_start,
                reaches_end: self.reaches_end,
            };
            follow_previews(&mut notebook.notes, patch, &before, run);
        }
    }

    /// When the next save is due: a short delay after the last edit or settled change of a setting, or later when
    /// storage refused a save and it waits to be tried again. A refused save keeps it due until it is tried again,
    /// whatever it held: blocks, the window's place, the sidebars, the person's choices, note heights or the viewport
    /// anchor. `None` when nothing is unsaved and no refused save waits.
    #[must_use]
    pub fn save_due(&self) -> Option<Time> {
        self.saving.due()
    }

    /// Saves at `now` what is unsaved, with what `view` holds that is not saved yet, and waits for storage to answer.
    /// Says whether a save was sent; [`Self::take_save_written`] says whether storage wrote one. A save storage refuses
    /// leaves the blocks unsaved, to be tried again later. After a failure ([`Self::failure`]) it sends nothing, leaves
    /// what is unsaved unsaved and due again when a refused save would be tried again, and says so.
    pub fn save(&mut self, view: Option<ViewToSave>, now: Time) -> bool {
        if !self.send_save(view, now) {
            return false;
        }
        self.wait_for_replies();
        true
    }

    /// Saves as [`Self::save`] does as the person leaves the app at `now`, and saves that time as when the library was
    /// last in use, whether or not anything else is unsaved. A save storage refuses is tried again with the time then.
    pub fn save_on_leaving(&mut self, view: Option<ViewToSave>, now: Time) -> bool {
        self.saving.note_leaving();
        self.save(view, now)
    }

    /// When the library was last in use before this opened it, which [`Self::open`] asked for right after opening the
    /// file, waiting for storage to answer; `None` when no save has said so or storage failed.
    pub fn last_in_use_at_open(&mut self) -> Option<Time> {
        self.wait_for_replies();
        self.saving.last_in_use_at_open()
    }

    pub(crate) fn send_save(&mut self, view: Option<ViewToSave>, now: Time) -> bool {
        if self.failure.is_some() {
            self.saving.put_off(now);
            return false;
        }
        let view = view.map(|view| self.without_untouched_notes(view));
        let Some(notebook) = self.notebook.as_ref() else {
            return false;
        };
        let request = SaveRequest {
            number: RequestNumber(self.next_request_number),
            sent_at: now,
        };
        let Some(save) = self.saving.save_to_send(notebook, view, request) else {
            return false;
        };
        self.send(StorageRequest::Save(Box::new(save)), AwaitedAnswer::Saved);
        true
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

    pub(crate) fn send(&mut self, request: StorageRequest, awaited: AwaitedAnswer) {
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

    pub(crate) fn fail(&mut self, error: LibraryError) {
        self.failure.get_or_insert(error);
        self.awaited.clear();
        self.saving.take_back_unanswered();
    }
}

pub fn count_as_usize(count: u32) -> usize {
    usize::try_from(count).unwrap_or(usize::MAX)
}
