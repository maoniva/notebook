use notebook_model::{BlockId, NoteBlock};
use notebook_store::{
    BlocksRead, BlocksRequest, Direction, FingerprintedTextLayoutEnvironment, LaunchedNotebook,
    StorageAnswer, StorageReply,
};

use crate::awaited_answers::AwaitedAnswer;
use crate::library_error::LibraryError;
use crate::open_library::{OpenLibrary, OpenNotebook, count_as_usize};

/// The last block storage gave a read at one end of the loaded blocks, which may be past that end when the read's
/// blocks were left out, each removed and not saved yet or loaded already: a read on from `edge` starts at `stored`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StoredPast {
    pub edge: BlockId,
    pub stored: BlockId,
}

impl OpenLibrary {
    pub(crate) fn take_in_reply(&mut self, reply: StorageReply) -> bool {
        let Some(place) = self
            .awaited
            .iter()
            .position(|(number, _)| *number == reply.request_number)
        else {
            return false;
        };
        let (_, awaited) = self.awaited.remove(place);
        let brings_blocks = awaited.brings_blocks();
        match (awaited, reply.answer) {
            (AwaitedAnswer::Saved, answer) => {
                if answer.is_ok() {
                    self.forget_stored_past_removed();
                }
                self.saving.take_in_answer(reply.request_number, &answer);
            }
            (AwaitedAnswer::RemoteChange, answer) => self.take_in_remote_written(answer),
            (awaited, Ok(answer)) => self.take_in(awaited, answer),
            (_, Err(error)) => self.fail(LibraryError::Store(error)),
        }
        brings_blocks
    }

    /// Whether storage wrote a save since this was last asked: one [`OpenLibrary::save`] sent, or one sent before
    /// a read so that the read finds what was unsaved.
    pub const fn take_save_written(&mut self) -> bool {
        self.saving.take_save_written()
    }

    fn take_in(&mut self, awaited: AwaitedAnswer, answer: StorageAnswer) {
        match (awaited, answer) {
            (AwaitedAnswer::Opened, StorageAnswer::Opened) => {}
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
                self.keep_what_the_launch_read_saved(environment);
            }
            (AwaitedAnswer::DeletedNotes, StorageAnswer::DeletedNotes(deleted)) => {
                self.deleted_notes = Some(deleted);
                self.put_deleted_notes_in_order();
            }
            (AwaitedAnswer::WholeNote, StorageAnswer::Blocks(read)) => {
                self.whole_note = Some(read.blocks);
            }
            (AwaitedAnswer::Blocks(request), StorageAnswer::Blocks(read)) => {
                self.take_in_blocks(request, read);
            }
            (AwaitedAnswer::Blocks(request), StorageAnswer::BlocksAround(around)) => {
                let read = BlocksRead {
                    blocks: around.blocks,
                    list_numbering: Some(around.list_numbering),
                };
                self.take_in_blocks(request, read);
            }
            (AwaitedAnswer::LoadedNote(request), StorageAnswer::Blocks(read)) => {
                self.take_in_loaded_note(request, read);
            }
            (AwaitedAnswer::Around(request, notes_since), StorageAnswer::BlocksAround(around)) => {
                self.take_in_blocks_around(request, notes_since, around);
            }
            (AwaitedAnswer::Search(search), StorageAnswer::SearchHits(hits)) => {
                self.take_in_search_hits(search, hits);
            }
            (awaited, answer) => self.take_in_read_at_open(awaited, answer),
        }
    }

    fn take_in_read_at_open(&mut self, awaited: AwaitedAnswer, answer: StorageAnswer) {
        match (awaited, answer) {
            (AwaitedAnswer::WindowPlace, StorageAnswer::WindowPlace(place)) => {
                self.saving.take_in_window_place(place);
            }
            (AwaitedAnswer::Settings, StorageAnswer::Settings(stored)) => {
                self.take_in_stored_settings(stored);
            }
            (AwaitedAnswer::IgnoredWords, StorageAnswer::IgnoredWords(stored)) => {
                self.saving.ignored_words.take_in(&stored);
            }
            (AwaitedAnswer::Sidebars, StorageAnswer::Sidebars(sidebars)) => {
                self.saving.take_in_sidebars(sidebars);
            }
            (AwaitedAnswer::Choices, StorageAnswer::Choices(choices)) => {
                self.saving.take_in_choices(choices);
            }
            (AwaitedAnswer::LastInUse, StorageAnswer::LastInUse(last_in_use)) => {
                self.saving.take_in_last_in_use(last_in_use);
            }
            (_, answer) => unreachable!("storage answered {answer:?} to {awaited:?}"),
        }
    }

    fn keep_what_the_launch_read_saved(&mut self, environment: FingerprintedTextLayoutEnvironment) {
        if let Some(notebook) = self.notebook.as_ref() {
            self.saving.take_in_launch(notebook, Some(environment));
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
        let anchor_place = launched
            .viewport_anchor
            .and_then(|anchor| NoteBlock::place_in(&launched.blocks, anchor.block));
        let read_before = anchor_place.unwrap_or(0);
        let read_after = launched.blocks.len() - read_before;
        self.reaches_start = read_before < count_as_usize(blocks_before);
        self.reaches_end = read_after < count_as_usize(blocks_after);
        self.notebooks = launched.notebooks;
        self.note_order = launched.note_order;
        self.wanted_note_order = launched.note_order;
        *self.loaded_blocks = launched.blocks;
        self.list_numbering_before_loaded = launched.list_numbering;
        self.notebook = Some(OpenNotebook {
            id: launched.id,
            name: launched.name,
            notes: launched.notes,
            viewport_anchor: launched.viewport_anchor,
        });
    }

    pub(crate) fn next_read_from(&self, direction: Direction) -> Option<BlockId> {
        let reaches = match direction {
            Direction::Forward => self.reaches_end,
            Direction::Backward => self.reaches_start,
        };
        let (edge, stored) = self.edge_and_stored_past(direction).filter(|_| !reaches)?;
        let stored = stored.filter(|stored| !self.saving.has_sent_removal(*stored));
        Some(stored.unwrap_or(edge))
    }

    fn reads_on_from(&self, direction: Direction, from: BlockId) -> bool {
        self.edge_and_stored_past(direction)
            .is_some_and(|(edge, stored)| from == edge || stored == Some(from))
    }

    fn edge_and_stored_past(&self, direction: Direction) -> Option<(BlockId, Option<BlockId>)> {
        let (edge, past) = match direction {
            Direction::Forward => (self.loaded_blocks.last(), self.stored_past_end),
            Direction::Backward => (self.loaded_blocks.first(), self.stored_past_start),
        };
        let edge = edge?.block.id();
        let past = past.filter(|past| past.edge == edge);
        Some((edge, past.map(|past| past.stored)))
    }

    pub(crate) const fn stored_past_mut(
        &mut self,
        direction: Direction,
    ) -> &mut Option<StoredPast> {
        match direction {
            Direction::Forward => &mut self.stored_past_end,
            Direction::Backward => &mut self.stored_past_start,
        }
    }

    pub(crate) const fn forget_stored_past(&mut self) {
        self.stored_past_start = None;
        self.stored_past_end = None;
    }

    fn forget_stored_past_removed(&mut self) {
        for past in [&mut self.stored_past_start, &mut self.stored_past_end] {
            past.take_if(|past| self.saving.removes(past.stored));
        }
    }

    fn take_in_blocks(&mut self, request: BlocksRequest, read: BlocksRead) {
        let BlocksRead {
            mut blocks,
            list_numbering,
        } = read;
        let reaches = blocks.len() < count_as_usize(request.count);
        let stored_last = match request.direction {
            Direction::Forward => blocks.last(),
            Direction::Backward => blocks.first(),
        }
        .map(|note_block| note_block.block.id());
        self.saving.put_over_stored(&mut blocks);
        blocks.retain(|note_block| self.place_of(note_block.block.id()).is_none());
        let past = |edge: Option<&NoteBlock>| {
            edge.zip(stored_last).map(|(edge, stored)| StoredPast {
                edge: edge.block.id(),
                stored,
            })
        };
        if !self.reads_on_from(request.direction, request.from) {
            return;
        }
        match request.direction {
            Direction::Forward => {
                self.loaded_blocks.extend(blocks);
                self.reaches_end = reaches;
                self.stored_past_end = past(self.loaded_blocks.last());
            }
            Direction::Backward => {
                self.loaded_blocks.splice(..0, blocks);
                if let Some(list_numbering) = list_numbering {
                    self.list_numbering_before_loaded = list_numbering;
                }
                self.reaches_start = reaches;
                self.stored_past_start = past(self.loaded_blocks.first());
            }
        }
        self.put_blocks_not_stored_among_loaded();
    }
}
