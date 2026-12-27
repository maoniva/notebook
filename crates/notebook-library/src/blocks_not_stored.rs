use std::collections::{HashMap, HashSet};

use notebook_model::{BlockId, ListNumbering, NoteBlock, NoteId};
use notebook_store::{BlocksRequest, Direction, NoteRequest, PlaceRequest, StorageRequest};

use crate::OpenLibrary;
use crate::open_library::AwaitedAnswer;

const PAST_THE_LAST_BLOCK: u64 = u64::MAX;

impl OpenLibrary {
    pub(crate) fn put_blocks_not_stored_among_loaded(&mut self) {
        let loaded: HashSet<BlockId> = (self.loaded_blocks.iter())
            .map(|loaded| loaded.block.id())
            .collect();
        let missing: Vec<NoteBlock> = (self.untouched_notes.blocks().iter())
            .chain(self.saving.blocks_put())
            .filter(|put| !loaded.contains(&put.block.id()))
            .cloned()
            .collect();
        let Some(notebook) = self.notebook.as_ref().filter(|_| !missing.is_empty()) else {
            return;
        };
        let note_places: HashMap<NoteId, usize> = (notebook.notes.iter().enumerate())
            .map(|(place, summary)| (summary.id, place))
            .collect();
        let place_of = |note_block: &NoteBlock| {
            let note_place = note_places.get(&note_block.note)?;
            Some((*note_place, note_block.block.order_key().clone()))
        };
        let first = self.loaded_blocks.first().and_then(place_of);
        let last = self.loaded_blocks.last().and_then(place_of);
        let is_reached = |put: &NoteBlock| {
            place_of(put).is_some_and(|place| {
                let after_start = first.as_ref().is_some_and(|first| *first < place);
                let before_end = last.as_ref().is_some_and(|last| place < *last);
                (after_start || self.reaches_start) && (before_end || self.reaches_end)
            })
        };
        let reached: Vec<NoteBlock> = missing.into_iter().filter(is_reached).collect();
        if reached.is_empty() {
            return;
        }
        let first_before = self.loaded_blocks.first().map(|first| first.block.id());
        self.loaded_blocks.extend(reached);
        self.loaded_blocks.sort_by_cached_key(place_of);
        if self.loaded_blocks.first().map(|first| first.block.id()) != first_before {
            self.list_numbering_before_loaded = ListNumbering::default();
        }
    }

    pub(crate) fn read_more_beside_untouched(&mut self, note: NoteId, request: BlocksRequest) {
        let BlocksRequest {
            direction, count, ..
        } = request;
        let Some(beside) = self.saved_note_beside(note, direction) else {
            match direction {
                Direction::Forward => self.reaches_end = true,
                Direction::Backward => self.reaches_start = true,
            }
            self.put_blocks_not_stored_among_loaded();
            return;
        };
        if self.saving.holds_note(beside) {
            self.send_unsaved_save();
        }
        let (order, blocks_before, blocks_after) = match direction {
            Direction::Forward => (0, 0, count),
            Direction::Backward => (PAST_THE_LAST_BLOCK, count - 1, 1),
        };
        let around = PlaceRequest {
            note: beside,
            order,
            blocks_before,
            blocks_after,
            note_order: self.note_order,
        };
        self.send(
            StorageRequest::ReadAround(around),
            AwaitedAnswer::Blocks(request),
        );
    }

    pub(crate) fn load_untouched_note(&mut self, request: NoteRequest) {
        self.awaited.retain(|(_, awaited)| {
            !matches!(
                awaited,
                AwaitedAnswer::Blocks(_) | AwaitedAnswer::LoadedNote(_) | AwaitedAnswer::Around(..)
            )
        });
        let blocks = self.untouched_notes.blocks_of(request.note);
        self.put_note_in_place_of_loaded(request.note, blocks, true, true);
    }

    pub(crate) fn place_beside_untouched(&self, request: PlaceRequest) -> Option<PlaceRequest> {
        let before = self.saved_note_beside(request.note, Direction::Backward);
        let beside = before.map(|before| (before, PAST_THE_LAST_BLOCK));
        let (note, order) = beside.or_else(|| {
            let after = self.saved_note_beside(request.note, Direction::Forward)?;
            Some((after, 0))
        })?;
        Some(PlaceRequest {
            note,
            order,
            ..request
        })
    }

    pub(crate) fn untouched_block_at(&self, request: PlaceRequest) -> Option<BlockId> {
        let blocks = self.untouched_notes.blocks_of(request.note);
        let order = usize::try_from(request.order).unwrap_or(usize::MAX);
        let at_place = blocks.get(order).or_else(|| blocks.last())?;
        Some(at_place.block.id())
    }
}
