use notebook_model::{Block, BlockId, BlockParts, Indent, Kind, NoteBlock, Time};
use notebook_store::{NoteToPut, Save};
use notebook_sync_contract::SyncStatus;
use notebook_test_support::LibraryRows;
use notebook_test_support::sync_harness::{AppSide, HarnessServer, RoundEnd};
use sync_protocol::{ServerFailure, SyncServer};

use crate::answered_by::AnsweredBy;
use crate::notes::{
    CREATED, block_id, library_of_a_note, library_of_notes, note_id, note_of_blocks, notebook_id,
    order_key,
};
use crate::opened_library::{opened, rows_of};
use crate::two_devices::{TwoDevices, engine_in_foreground, save_to};

fn given_block_id() -> BlockId {
    BlockId::new(note_id(0).id())
}

fn remove_block(library_file: &std::path::Path, number: u8) {
    save_to(
        library_file,
        Save {
            blocks_to_remove: vec![block_id(0, number)],
            ..Save::default()
        },
    );
}

fn blocks_of_note_0(rows: &LibraryRows) -> Vec<(BlockId, Kind, String)> {
    rows.notes
        .iter()
        .filter(|(note, _)| note.id == note_id(0))
        .flat_map(|(_, blocks)| {
            blocks
                .iter()
                .map(|block| (block.id(), block.kind(), block.text().to_owned()))
        })
        .collect()
}

fn one_given_block() -> Vec<(BlockId, Kind, String)> {
    vec![(given_block_id(), Kind::Body, String::new())]
}

#[test]
fn a_note_whose_blocks_two_devices_removed_holds_one_empty_body_block_on_both() {
    let mut server = HarnessServer::default();
    let mut devices = TwoDevices::synced(
        &mut server,
        "tests/a-note-left-with-no-block",
        library_of_a_note(&["First", "Second"]),
    );

    remove_block(&devices.a_library, 0);
    remove_block(&devices.b_library, 1);
    for _ in 0..2 {
        devices.a_syncs(&mut server);
        devices.b_syncs(&mut server);
    }

    assert_eq!(
        blocks_of_note_0(&rows_of(&devices.a_library)),
        one_given_block()
    );
    assert_eq!(
        blocks_of_note_0(&rows_of(&devices.b_library)),
        one_given_block()
    );
}

#[test]
fn a_note_a_page_leaves_with_no_block_is_given_one_though_the_next_page_fails() {
    let mut server = HarnessServer::default();
    let mut devices = TwoDevices::synced(
        &mut server,
        "tests/a-note-left-with-no-block-mid-pull",
        library_of_a_note(&["First", "Second"]),
    );
    remove_block(&devices.b_library, 1);
    remove_block(&devices.a_library, 0);
    devices.a_syncs(&mut server);
    let lines = |count: u8| (0..count).map(|number| format!("Line {number}"));
    save_to(&devices.a_library, note_of_blocks(5, lines(250)));
    save_to(&devices.a_library, note_of_blocks(6, lines(250)));
    devices.a_syncs(&mut server);
    let (b_storage, b_part_work) = opened(&devices.b_library);
    let (mut engine, _app_end) = engine_in_foreground(b_part_work.clone(), 2);
    let mut pulls = 0;
    let mut second_pull_unanswered = AnsweredBy::new(
        server.memory().expect("the in-memory server"),
    )
    .pulls(move |server, signed, request| {
        pulls += 1;
        if pulls == 2 {
            return Err(ServerFailure::NoReply);
        }
        server.pull(signed, request)
    });

    let done = engine
        .run_round(
            &mut second_pull_unanswered,
            &mut AppSide::Storage(&b_storage, &mut devices.b_keys),
            RoundEnd::AtRest,
        )
        .expect("B applies the first page and is not answered the second");

    assert_eq!(done.statuses.last(), Some(&SyncStatus::Offline));
    let rows = LibraryRows::read(&b_part_work).expect("B's rows");
    assert_eq!(blocks_of_note_0(&rows), one_given_block());
}

#[test]
fn a_note_left_with_no_block_by_a_remote_change_is_given_one_though_the_device_crashes_after_it() {
    let mut server = HarnessServer::default();
    let mut devices = TwoDevices::synced(
        &mut server,
        "tests/a-note-left-with-no-block-before-a-crash",
        library_of_a_note(&["First", "Second"]),
    );
    remove_block(&devices.b_library, 1);
    remove_block(&devices.a_library, 0);
    devices.a_syncs(&mut server);
    let (b_storage, b_part_work) = opened(&devices.b_library);
    let (mut engine, _app_end) = engine_in_foreground(b_part_work, 2);

    let done = engine
        .run_round(
            server.contract(),
            &mut AppSide::Storage(&b_storage, &mut devices.b_keys),
            RoundEnd::CrashAfterRemoteChanges(1),
        )
        .expect("B writes A's removal and crashes");
    drop(engine);
    drop(b_storage);
    devices.b_syncs(&mut server);

    assert!(done.crashed);
    assert_eq!(
        blocks_of_note_0(&rows_of(&devices.b_library)),
        one_given_block()
    );
}

#[test]
fn a_note_whose_given_block_this_device_removed_is_given_it_again() {
    let mut server = HarnessServer::default();
    let mut library = library_of_a_note(&["First"]);
    library.blocks.push(NoteBlock {
        note: note_id(0),
        block: Block::new(BlockParts {
            id: given_block_id(),
            order_key: order_key(1),
            kind: Kind::Body,
            indent: Indent::new(0).expect("an indent"),
            text: "Typed into a given block".to_owned(),
            spans: Vec::new(),
            sources: Vec::new(),
            annotations: Vec::new(),
        })
        .expect("a block"),
    });
    let mut devices = TwoDevices::synced(&mut server, "tests/a-given-block-given-again", library);
    save_to(
        &devices.b_library,
        Save {
            blocks_to_remove: vec![given_block_id()],
            ..Save::default()
        },
    );
    remove_block(&devices.a_library, 0);
    devices.a_syncs(&mut server);

    devices.b_syncs(&mut server);
    devices.a_syncs(&mut server);

    assert_eq!(
        blocks_of_note_0(&rows_of(&devices.b_library)),
        one_given_block()
    );
    assert_eq!(
        blocks_of_note_0(&rows_of(&devices.a_library)),
        one_given_block()
    );
}

#[test]
fn a_note_in_recently_deleted_left_with_no_block_is_given_none() {
    let mut server = HarnessServer::default();
    let mut devices = TwoDevices::synced(
        &mut server,
        "tests/a-note-in-recently-deleted-left-with-no-block",
        library_of_a_note(&["First", "Second"]),
    );
    save_to(
        &devices.b_library,
        Save {
            notes: vec![NoteToPut {
                id: note_id(0),
                notebook: notebook_id(),
                created: Time::from_unix_millis(CREATED),
                modified: Time::from_unix_millis(CREATED + 1),
                written: None,
                deleted: Some(Time::from_unix_millis(CREATED + 1)),
            }],
            blocks_to_remove: vec![block_id(0, 1)],
            ..Save::default()
        },
    );
    remove_block(&devices.a_library, 0);
    devices.a_syncs(&mut server);

    devices.b_syncs(&mut server);

    assert_eq!(blocks_of_note_0(&rows_of(&devices.b_library)), []);
}

fn given_block_in(note: u8, text: &str) -> NoteBlock {
    NoteBlock {
        note: note_id(note),
        block: Block::new(BlockParts {
            id: given_block_id(),
            order_key: order_key(1),
            kind: Kind::Body,
            indent: Indent::new(0).expect("an indent"),
            text: text.to_owned(),
            spans: Vec::new(),
            sources: Vec::new(),
            annotations: Vec::new(),
        })
        .expect("a block"),
    }
}

fn moved_given_block_and_removed_block_0(folder: &str, mover_is_a: bool) -> TwoDevices {
    let mut server = HarnessServer::default();
    let mut library = library_of_notes(&[1, 1]);
    library
        .blocks
        .push(given_block_in(0, "Typed into a given block"));
    let mut devices = TwoDevices::synced(&mut server, folder, library);
    let (mover, remover) = if mover_is_a {
        (&devices.a_library, &devices.b_library)
    } else {
        (&devices.b_library, &devices.a_library)
    };
    save_to(
        mover,
        Save {
            blocks: vec![given_block_in(1, "Typed into a given block")],
            ..Save::default()
        },
    );
    remove_block(remover, 0);
    for _ in 0..2 {
        devices.a_syncs(&mut server);
        devices.b_syncs(&mut server);
    }
    devices
}

fn kinds_and_texts_of_note_0(rows: &LibraryRows) -> Vec<(Kind, String)> {
    blocks_of_note_0(rows)
        .into_iter()
        .map(|(_, kind, text)| (kind, text))
        .collect()
}

fn blocks_of_note_1(rows: &LibraryRows) -> Vec<(BlockId, String)> {
    rows.notes
        .iter()
        .filter(|(note, _)| note.id == note_id(1))
        .flat_map(|(_, blocks)| {
            blocks
                .iter()
                .map(|block| (block.id(), block.text().to_owned()))
        })
        .collect()
}

fn assert_moved_and_given_a_new_block(devices: &TwoDevices) {
    for library_file in [&devices.a_library, &devices.b_library] {
        let rows = rows_of(library_file);
        assert_eq!(
            blocks_of_note_1(&rows),
            [
                (block_id(1, 0), "Block 0 of note 1".to_owned()),
                (given_block_id(), "Typed into a given block".to_owned()),
            ]
        );
        assert_eq!(
            kinds_and_texts_of_note_0(&rows),
            [(Kind::Body, String::new())]
        );
        assert_ne!(blocks_of_note_0(&rows)[0].0, given_block_id());
    }
}

#[test]
fn a_note_whose_given_block_another_device_moved_away_is_given_a_new_block_and_the_move_kept() {
    let devices =
        moved_given_block_and_removed_block_0("tests/a-given-block-moved-by-another-device", true);

    assert_moved_and_given_a_new_block(&devices);
}

#[test]
fn a_note_whose_given_block_this_device_moved_away_is_given_a_new_block_and_the_move_kept() {
    let devices =
        moved_given_block_and_removed_block_0("tests/a-given-block-moved-on-this-device", false);

    assert_moved_and_given_a_new_block(&devices);
}
