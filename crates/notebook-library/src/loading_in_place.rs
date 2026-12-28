use std::cmp::Ordering;

use notebook_model::{BlockId, NoteBlock, NoteId};
use notebook_store::{
    BlocksAround, BlocksRead, Direction, NotePart, NoteRequest, PlaceRequest, StorageRequest,
};

use crate::awaited_answers::{AwaitedAnswer, NotesSinceSent};
use crate::open_library::{OpenLibrary, count_as_usize};

impl OpenLibrary {
    /// Asks for the blocks of `part` of `note`, which take the place of the loaded blocks when they come. A read of
    /// more at either end that is still awaited is then not taken in. Unsaved blocks are sent to be saved first, so
    /// the read finds them as they are. An untouched note's blocks, which no save holds, take their place at once.
    pub fn load_note(&mut self, note: NoteId, part: NotePart) {
        let request = NoteRequest { note, part };
        if self.note_is_untouched(note) {
            self.load_untouched_note(note);
            return;
        }
        self.load_in_place_of_loaded(
            StorageRequest::ReadNote(request),
            AwaitedAnswer::LoadedNote(request),
        );
    }

    /// Asks for the blocks around the place `request` names, crossing from note to note in the note order the
    /// library holds, which take the place of the loaded blocks when they come, as [`Self::load_note`]'s do. Once
    /// they are taken in, [`Self::block_at_place`] names the block at the place.
    ///
    /// For a place in an untouched note, whose blocks no save holds, it asks for the blocks around the end of the
    /// nearest saved note before it, or the start of the nearest after it, and the untouched note's blocks are put
    /// among them. With no saved note in the notebook, the untouched note's blocks take their place at once.
    pub fn load_around(&mut self, request: PlaceRequest) {
        let request = PlaceRequest {
            note_order: self.note_order,
            ..request
        };
        let asked = if self.note_is_untouched(request.note) {
            let Some(beside) = self.place_beside_untouched(request) else {
                self.load_untouched_note(request.note);
                self.block_at_place = self.untouched_block_at(request);
                return;
            };
            beside
        } else {
            request
        };
        self.load_in_place_of_loaded(
            StorageRequest::ReadAround(asked),
            AwaitedAnswer::Around(request, NotesSinceSent::Unmoved),
        );
    }

    /// Asks for the blocks of `notes` not loaded beyond either end of the loaded blocks, so that the loaded blocks
    /// hold the whole of each of `notes` they hold any of, with the block of the next note beside them, and says at
    /// which ends it asked. The loaded blocks grow at that end, as [`Self::read_more`] grows them. Each end asks for
    /// at most the note's blocks not loaded and one more, since where the note's other blocks lie is not known
    /// before they come; [`Self::let_go_beyond_rest_of_notes`] then lets go of what came beyond the block beside it.
    pub fn read_rest_of_notes(&mut self, notes: &[NoteId]) -> Vec<Direction> {
        let mut asked = Vec::new();
        for direction in [Direction::Backward, Direction::Forward] {
            let edge = match direction {
                Direction::Backward => self.loaded_blocks.first(),
                Direction::Forward => self.loaded_blocks.last(),
            };
            let Some(note) = edge.map(|note_block| note_block.note) else {
                return asked;
            };
            let block_count = self
                .notebook
                .as_ref()
                .and_then(|notebook| notebook.notes.iter().find(|summary| summary.id == note))
                .map(|summary| summary.block_count);
            let (true, Some(block_count)) = (notes.contains(&note), block_count) else {
                continue;
            };
            let reaches_there = match direction {
                Direction::Backward => self.reaches_start,
                Direction::Forward => self.reaches_end,
            };
            if !reaches_there && !self.is_reading_more(direction) {
                let loaded_of_note = self
                    .loaded_blocks
                    .iter()
                    .filter(|note_block| note_block.note == note)
                    .count();
                let not_loaded =
                    block_count.saturating_sub(u64::try_from(loaded_of_note).unwrap_or(u64::MAX));
                self.read_more(direction, count_with_next_block(not_loaded));
                asked.push(direction);
            }
        }
        asked
    }

    /// Once the reads [`Self::read_rest_of_notes`] asked for at the ends `read` are taken in, lets go of the blocks
    /// they brought beyond the block beside `notes`, keeping `kept` loaded, as [`Self::unload`] does.
    pub fn let_go_beyond_rest_of_notes(
        &mut self,
        notes: &[NoteId],
        read: &[Direction],
        kept: &[BlockId],
    ) {
        let in_notes = |note_block: &NoteBlock| notes.contains(&note_block.note);
        let (Some(first), Some(last)) = (
            self.loaded_blocks.iter().position(in_notes),
            self.loaded_blocks.iter().rposition(in_notes),
        ) else {
            return;
        };
        let beyond_after = self.loaded_blocks.len().saturating_sub(last + 2);
        if read.contains(&Direction::Backward) {
            self.unload(Direction::Backward, first.saturating_sub(1), kept);
        }
        if read.contains(&Direction::Forward) {
            self.unload(Direction::Forward, beyond_after, kept);
        }
    }

    /// Asks for the blocks beyond the loaded ones from `from`, a note they hold, to the end of `to` furthest from it,
    /// and up to as many more beyond it as those notes have loaded. Unsaved changes are sent to be saved first, so the
    /// read finds no note that has left the notebook. Asks for nothing when the two are one note, when the notebook
    /// does not hold both, or when a read at that end is awaited.
    pub fn read_on_to_note(&mut self, from: NoteId, to: NoteId) {
        let Some(notes) = self.notebook.as_ref().map(|notebook| &notebook.notes) else {
            return;
        };
        let place_of = |note| notes.iter().position(|held| held.id == note);
        let (Some(from), Some(to)) = (place_of(from), place_of(to)) else {
            return;
        };
        let (direction, between) = match to.cmp(&from) {
            Ordering::Less => (Direction::Backward, to..=from),
            Ordering::Equal => return,
            Ordering::Greater => (Direction::Forward, from..=to),
        };
        let count: u64 = notes[between].iter().map(|note| note.block_count).sum();
        self.send_unsaved_save();
        self.read_more(direction, u32::try_from(count).unwrap_or(u32::MAX));
    }

    pub(crate) fn send_unsaved_save(&mut self) {
        if let Some(last_edit) = self.saving.last_edit() {
            self.send_save(None, last_edit);
        }
    }

    /// The block at the place of the last read around a place, once its blocks are taken in and while nothing else
    /// has taken the place of the loaded blocks.
    #[must_use]
    pub const fn block_at_place(&self) -> Option<BlockId> {
        self.block_at_place
    }

    fn load_in_place_of_loaded(&mut self, request: StorageRequest, awaited: AwaitedAnswer) {
        self.send_unsaved_save();
        self.awaited
            .retain(|(_, awaited)| !matches!(awaited, AwaitedAnswer::Blocks(_)));
        self.send(request, awaited);
    }

    pub(crate) fn take_in_loaded_note(&mut self, request: NoteRequest, read: BlocksRead) {
        let BlocksRead {
            mut blocks,
            list_numbering,
        } = read;
        let read = blocks.len();
        self.saving.put_over_stored(&mut blocks);
        let (from_start, to_end) = match request.part {
            NotePart::First(count) => (true, read < count_as_usize(count)),
            NotePart::Last(count) => (read < count_as_usize(count), true),
            NotePart::Whole => (true, true),
        };
        let notes = self
            .notebook
            .as_ref()
            .map_or(&[][..], |notebook| &notebook.notes);
        let is_first = notes.first().map(|first| first.id) == Some(request.note);
        let is_last = notes.last().map(|last| last.id) == Some(request.note);
        self.reaches_start = is_first && from_start;
        self.reaches_end = is_last && to_end;
        *self.loaded_blocks = blocks;
        self.forget_stored_past();
        self.list_numbering_before_loaded = list_numbering.unwrap_or_default();
        self.block_at_place = None;
        self.put_blocks_not_stored_among_loaded();
    }

    pub(crate) fn take_in_blocks_around(
        &mut self,
        request: PlaceRequest,
        notes_since: NotesSinceSent,
        around: BlocksAround,
    ) {
        let BlocksAround {
            mut blocks,
            place_index,
            list_numbering,
        } = around;
        let read_at_place = (blocks.get(place_index)).map(|at_place| at_place.block.id());
        let read_after = blocks.len() - place_index.min(blocks.len());
        self.reaches_start = place_index < count_as_usize(request.blocks_before);
        self.reaches_end = read_after < count_as_usize(request.blocks_after);
        self.saving.put_over_stored(&mut blocks);
        *self.loaded_blocks = blocks;
        self.forget_stored_past();
        self.list_numbering_before_loaded = list_numbering;
        self.put_blocks_not_stored_among_loaded();
        self.block_at_place = (self.untouched_block_at(request))
            .filter(|untouched| self.place_of(*untouched).is_some())
            .or(read_at_place);
        if let (NotesSinceSent::Moved, Some(at_place)) = (notes_since, self.block_at_place) {
            self.keep_run_beside(at_place);
        }
    }
}

fn count_with_next_block(block_count: u64) -> u32 {
    u32::try_from(block_count.saturating_add(1)).unwrap_or(u32::MAX)
}
