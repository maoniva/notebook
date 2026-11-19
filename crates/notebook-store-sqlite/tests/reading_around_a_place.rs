use notebook_model::BlockId;
use notebook_store::{BlocksAround, PlaceRequest, Save, StorageAnswer, StorageRequest, StoreError};

use crate::support::{Asker, block_id, new_library_path, note_id, notebook_save};

fn save(asker: &mut Asker, save: Save) {
    assert_eq!(
        asker.ask(StorageRequest::Save(Box::new(save))),
        Ok(StorageAnswer::Saved)
    );
}

fn place(note: u32, order: u64, blocks_before: u32, blocks_after: u32) -> PlaceRequest {
    PlaceRequest {
        note: note_id(note),
        order,
        blocks_before,
        blocks_after,
    }
}

fn read_around(asker: &mut Asker, request: PlaceRequest) -> (Vec<BlockId>, usize) {
    match asker.ask(StorageRequest::ReadAround(request)) {
        Ok(StorageAnswer::BlocksAround(BlocksAround {
            blocks,
            place_index,
        })) => (
            blocks
                .iter()
                .map(|note_block| note_block.block.id())
                .collect(),
            place_index,
        ),
        other => panic!("the blocks around the place are read, not {other:?}"),
    }
}

#[test]
fn the_blocks_around_a_block_s_order_in_a_note_are_read_across_notes() {
    let mut asker = Asker::open(&new_library_path());
    save(&mut asker, notebook_save(3, 5));
    assert_eq!(
        read_around(&mut asker, place(1, 2, 3, 4)),
        (
            vec![4, 5, 6, 7, 8, 9, 10]
                .into_iter()
                .map(block_id)
                .collect(),
            3
        )
    );
}

#[test]
fn a_read_around_a_place_stops_at_the_ends_of_the_notebook() {
    let mut asker = Asker::open(&new_library_path());
    save(&mut asker, notebook_save(2, 3));
    assert_eq!(
        read_around(&mut asker, place(0, 1, 5, 2)),
        (vec![0, 1, 2].into_iter().map(block_id).collect(), 1)
    );
    assert_eq!(
        read_around(&mut asker, place(1, 1, 1, 5)),
        (vec![3, 4, 5].into_iter().map(block_id).collect(), 1)
    );
}

#[test]
fn an_order_past_the_last_block_of_a_note_reads_around_its_last_block() {
    let mut asker = Asker::open(&new_library_path());
    save(&mut asker, notebook_save(3, 5));
    assert_eq!(
        read_around(&mut asker, place(0, 40, 1, 2)),
        (vec![3, 4, 5].into_iter().map(block_id).collect(), 1)
    );
}

#[test]
fn reading_around_a_place_in_a_note_that_is_not_there_is_refused() {
    let mut asker = Asker::open(&new_library_path());
    save(&mut asker, notebook_save(1, 2));
    assert_eq!(
        asker.ask(StorageRequest::ReadAround(place(4, 0, 1, 1))),
        Err(StoreError::UnknownNote)
    );
}
