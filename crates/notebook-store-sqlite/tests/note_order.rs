use notebook_model::{BlockId, NoteId, NoteOrder, Time};
use notebook_store::{
    BlocksAround, BlocksRequest, Direction, LaunchPlace, LaunchRequest, LaunchedNotebook,
    PlaceRequest, Save, SavedChoices, StorageAnswer, StorageRequest,
};

use crate::support::{Asker, CREATED, ENVIRONMENT, block_id, new_library, note_id, notebook_save};

const ORDERS: [NoteOrder; 3] = [NoteOrder::Written, NoteOrder::Created, NoteOrder::Modified];

fn notes_in_three_orders() -> Save {
    let mut save = notebook_save(4, 2);
    let modified = [4000, 1001, 3000, 2000];
    for (note, modified) in save.notes.iter_mut().zip(modified) {
        note.modified = Time::from_unix_millis(CREATED + modified);
    }
    save.notes[1].written = Some(20_000);
    save
}

fn asker_with_notes_in_three_orders() -> Asker {
    let mut asker = Asker::open_new();
    let save = notes_in_three_orders();
    assert_eq!(
        asker.ask(StorageRequest::Save(Box::new(save))),
        Ok(StorageAnswer::Saved)
    );
    asker
}

fn launch(asker: &mut Asker, note_order: Option<NoteOrder>) -> LaunchedNotebook {
    let request = LaunchRequest {
        opens_at: LaunchPlace::WhereItWas,
        notebook: None,
        note_order,
        environment: ENVIRONMENT,
        blocks_before: 2,
        blocks_after: 2,
        now: Time::from_unix_millis(CREATED + 5000),
    };
    match asker.ask(StorageRequest::ReadAtLaunch(request)) {
        Ok(StorageAnswer::ReadAtLaunch(Some(notebook))) => *notebook,
        other => panic!("the launch read finds a notebook, not {other:?}"),
    }
}

fn note_numbers(notes: &[NoteId]) -> Vec<u32> {
    notes
        .iter()
        .map(|note| {
            (0..4)
                .find(|number| note_id(*number) == *note)
                .expect("a note")
        })
        .collect()
}

fn block_numbers(blocks: &[BlockId]) -> Vec<u32> {
    blocks
        .iter()
        .map(|block| {
            (0..8)
                .find(|number| block_id(*number) == *block)
                .expect("a block")
        })
        .collect()
}

#[test]
fn the_read_at_launch_gives_the_notes_in_the_order_it_names() {
    let mut asker = asker_with_notes_in_three_orders();
    let orders = ORDERS.map(|order| {
        let notebook = launch(&mut asker, Some(order));
        assert_eq!(notebook.note_order, order);
        note_numbers(
            &notebook
                .notes
                .iter()
                .map(|note| note.id)
                .collect::<Vec<_>>(),
        )
    });
    assert_eq!(
        orders,
        [vec![1, 0, 2, 3], vec![0, 1, 2, 3], vec![1, 3, 2, 0]]
    );
}

#[test]
fn the_read_at_launch_gives_each_note_s_written_day() {
    let mut asker = asker_with_notes_in_three_orders();
    let notebook = launch(&mut asker, Some(NoteOrder::Created));
    let written: Vec<Option<i32>> = notebook.notes.iter().map(|note| note.written).collect();
    assert_eq!(written, [None, Some(20_000), None, None]);
}

#[test]
fn with_no_saved_anchor_a_notebook_opens_at_the_last_block_of_the_last_note_in_the_order() {
    let mut asker = asker_with_notes_in_three_orders();
    let anchors = ORDERS.map(|order| {
        let anchor = launch(&mut asker, Some(order))
            .viewport_anchor
            .expect("an anchor");
        (
            note_numbers(&[anchor.note])[0],
            block_numbers(&[anchor.block])[0],
        )
    });
    assert_eq!(anchors, [(3, 7), (3, 7), (0, 1)]);
}

fn read_blocks(asker: &mut Asker, request: BlocksRequest) -> Vec<u32> {
    match asker.ask(StorageRequest::ReadBlocks(request)) {
        Ok(StorageAnswer::Blocks(read)) => block_numbers(
            &read
                .blocks
                .iter()
                .map(|note_block| note_block.block.id())
                .collect::<Vec<_>>(),
        ),
        other => panic!("blocks are read, not {other:?}"),
    }
}

#[test]
fn blocks_beside_a_block_are_read_across_notes_in_the_order_the_read_names() {
    let mut asker = asker_with_notes_in_three_orders();
    let forward = ORDERS.map(|note_order| {
        read_blocks(
            &mut asker,
            BlocksRequest {
                from: block_id(1),
                direction: Direction::Forward,
                count: 3,
                note_order,
            },
        )
    });
    assert_eq!(forward, [vec![4, 5, 6], vec![2, 3, 4], vec![]]);
    let backward = ORDERS.map(|note_order| {
        read_blocks(
            &mut asker,
            BlocksRequest {
                from: block_id(6),
                direction: Direction::Backward,
                count: 3,
                note_order,
            },
        )
    });
    assert_eq!(backward, [vec![1, 4, 5], vec![3, 4, 5], vec![2, 3]]);
}

#[test]
fn the_blocks_around_a_place_are_read_across_notes_in_the_order_the_read_names() {
    let mut asker = asker_with_notes_in_three_orders();
    let request = PlaceRequest {
        note: note_id(2),
        order: 0,
        blocks_before: 2,
        blocks_after: 3,
        note_order: NoteOrder::Modified,
    };
    match asker.ask(StorageRequest::ReadAround(request)) {
        Ok(StorageAnswer::BlocksAround(BlocksAround {
            blocks,
            place_index,
            ..
        })) => {
            let ids: Vec<BlockId> = blocks
                .iter()
                .map(|note_block| note_block.block.id())
                .collect();
            assert_eq!((block_numbers(&ids), place_index), (vec![6, 7, 4, 5, 0], 2));
        }
        other => panic!("the blocks around the place are read, not {other:?}"),
    }
}

#[test]
fn the_read_at_launch_takes_the_saved_note_order_when_it_names_none() {
    let path = new_library();
    let mut asker = Asker::open(&path);
    let save = Save {
        choices: Some(SavedChoices {
            note_order: NoteOrder::Modified,
            ..SavedChoices::default()
        }),
        ..notes_in_three_orders()
    };
    assert_eq!(
        asker.ask(StorageRequest::Save(Box::new(save))),
        Ok(StorageAnswer::Saved)
    );
    asker.close();
    let mut asker = Asker::open(&path);
    let notebook = launch(&mut asker, None);
    assert_eq!(notebook.note_order, NoteOrder::Modified);
    let ids: Vec<NoteId> = notebook.notes.iter().map(|note| note.id).collect();
    assert_eq!(note_numbers(&ids), [1, 3, 2, 0]);
}

#[test]
fn with_no_choice_saved_the_read_at_launch_takes_the_written_order() {
    let mut asker = asker_with_notes_in_three_orders();
    assert_eq!(launch(&mut asker, None).note_order, NoteOrder::Written);
}
