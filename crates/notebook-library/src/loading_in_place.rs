use notebook_model::{BlockId, NoteId};
use notebook_store::{
    BlocksAround, BlocksRead, Direction, NotePart, NoteRequest, PlaceRequest, StorageRequest,
};

use crate::open_library::{AwaitedAnswer, OpenLibrary, count_as_usize};

impl OpenLibrary {
    /// Asks for the blocks of `part` of `note`, which take the place of the loaded blocks when they come. A read of
    /// more at either end that is still awaited is then not taken in. Unsaved blocks are sent to be saved first, so
    /// the read finds them as they are.
    pub fn load_note(&mut self, note: NoteId, part: NotePart) {
        let request = NoteRequest { note, part };
        self.load_in_place_of_loaded(
            StorageRequest::ReadNote(request),
            AwaitedAnswer::LoadedNote(request),
        );
    }

    /// Asks for the blocks around the place `request` names, which take the place of the loaded blocks when they
    /// come, as [`Self::load_note`]'s do. Once they are taken in, [`Self::block_at_place`] names the block at the
    /// place.
    pub fn load_around(&mut self, request: PlaceRequest) {
        self.load_in_place_of_loaded(
            StorageRequest::ReadAround(request),
            AwaitedAnswer::Around(request),
        );
    }

    /// Asks for the blocks of `notes` beyond either end of the loaded blocks, with the block of the next note beside
    /// them, so that the loaded blocks hold the whole of each of `notes` they hold any of, and says whether it asked.
    /// The loaded blocks grow at that end, as [`Self::read_more`] grows them.
    pub fn read_rest_of_notes(&mut self, notes: &[NoteId]) -> bool {
        let mut asked = false;
        for direction in [Direction::Backward, Direction::Forward] {
            let edge = match direction {
                Direction::Backward => self.loaded_blocks.first(),
                Direction::Forward => self.loaded_blocks.last(),
            };
            let Some(note) = edge.map(|note_block| note_block.note) else {
                return false;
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
                self.read_more(direction, count_with_next_block(block_count));
                asked = true;
            }
        }
        asked
    }

    /// The block at the place of the last read around a place, once its blocks are taken in and while nothing else
    /// has taken the place of the loaded blocks.
    #[must_use]
    pub const fn block_at_place(&self) -> Option<BlockId> {
        self.block_at_place
    }

    fn load_in_place_of_loaded(&mut self, request: StorageRequest, awaited: AwaitedAnswer) {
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
        self.send(request, awaited);
    }

    pub(crate) fn take_in_loaded_note(&mut self, request: NoteRequest, read: BlocksRead) {
        let BlocksRead {
            mut blocks,
            list_numbering,
        } = read;
        self.saving.put_over_stored(&mut blocks);
        let notes = self
            .notebook
            .as_ref()
            .map_or(&[][..], |notebook| &notebook.notes);
        let is_first = notes.first().map(|first| first.id) == Some(request.note);
        let is_last = notes.last().map(|last| last.id) == Some(request.note);
        let (from_start, to_end) = match request.part {
            NotePart::First(count) => (true, blocks.len() < count_as_usize(count)),
            NotePart::Last(count) => (blocks.len() < count_as_usize(count), true),
            NotePart::Whole => (true, true),
        };
        self.reaches_start = is_first && from_start;
        self.reaches_end = is_last && to_end;
        self.loaded_blocks = blocks;
        self.list_numbering_before_loaded = list_numbering.unwrap_or_default();
        self.block_at_place = None;
    }

    pub(crate) fn take_in_blocks_around(&mut self, request: PlaceRequest, around: BlocksAround) {
        let BlocksAround {
            mut blocks,
            place_index,
            list_numbering,
        } = around;
        self.block_at_place = blocks
            .get(place_index)
            .map(|note_block| note_block.block.id());
        let read_after = blocks.len() - place_index.min(blocks.len());
        self.reaches_start = place_index < count_as_usize(request.blocks_before);
        self.reaches_end = read_after < count_as_usize(request.blocks_after);
        self.saving.put_over_stored(&mut blocks);
        self.loaded_blocks = blocks;
        self.list_numbering_before_loaded = list_numbering;
    }
}

fn count_with_next_block(block_count: u64) -> u32 {
    u32::try_from(block_count.saturating_add(1)).unwrap_or(u32::MAX)
}
