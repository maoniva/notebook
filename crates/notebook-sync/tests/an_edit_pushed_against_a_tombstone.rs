use std::cell::Cell;
use std::path::{Path, PathBuf};

use host_test::TestKeyStore;
use notebook_model::{
    Block, BlockId, BlockParts, Id, Indent, Kind, NoteBlock, NoteId, NotebookId, OrderKey, Time,
};
use notebook_store::{NoteToPut, NotebookToPut, Save};
use notebook_sync_contract::{SyncStatus, ToEngine};
use notebook_test_support::sync_harness::{
    AppSide, DeviceEngine, HarnessServer, sync_library_file,
};
use notebook_test_support::{LibraryRows, ScratchFolder, make_library_file};

use sync_protocol::{ServerFailure, SyncServer};

use crate::answered_by::AnsweredBy;
use crate::opened_library::{opened, save};

const CREATED: i64 = 1_763_500_000_000;

fn id(bytes: [u8; 10]) -> Id {
    Id::new(Time::from_unix_millis(CREATED), bytes)
}

fn notebook_id() -> NotebookId {
    NotebookId::new(id([1, 0, 0, 0, 0, 0, 0, 0, 0, 0]))
}

fn note_id() -> NoteId {
    NoteId::new(id([2, 0, 0, 0, 0, 0, 0, 0, 0, 0]))
}

fn block_id(number: u8) -> BlockId {
    BlockId::new(id([3, number, 0, 0, 0, 0, 0, 0, 0, 0]))
}

fn order_key(number: u8) -> OrderKey {
    let first = OrderKey::between(None, None);
    if number == 1 {
        first
    } else {
        OrderKey::between(Some(&first), None)
    }
}

fn note_block(number: u8, text: &str) -> NoteBlock {
    NoteBlock {
        note: note_id(),
        block: Block::new(BlockParts {
            id: block_id(number),
            order_key: order_key(number),
            kind: Kind::Body,
            indent: Indent::new(0).expect("an indent"),
            text: text.to_owned(),
            spans: Vec::new(),
        })
        .expect("a block"),
    }
}

fn library_of_a_note_of_two_blocks() -> Save {
    Save {
        notebooks: vec![NotebookToPut {
            id: notebook_id(),
            name: "Journal".to_owned(),
            created: Time::from_unix_millis(CREATED),
        }],
        notes: vec![NoteToPut {
            id: note_id(),
            notebook: notebook_id(),
            created: Time::from_unix_millis(CREATED),
            modified: Time::from_unix_millis(CREATED),
            written: None,
            deleted: None,
        }],
        blocks: vec![
            note_block(1, "Plan the launch"),
            note_block(2, "Book the hall"),
        ],
        ..Save::default()
    }
}

fn texts_of_the_note(library_file: &Path) -> Vec<String> {
    let (_storage, part_work) = opened(library_file);
    let rows = LibraryRows::read(&part_work).expect("the rows");
    rows.notes
        .iter()
        .filter(|(note, _)| note.id == note_id() && note.deleted.is_none())
        .flat_map(|(_, blocks)| blocks.iter().map(|block| block.text().to_owned()))
        .collect()
}

struct NoteDeletedOnB {
    a_library: PathBuf,
    b_library: PathBuf,
    a_keys: TestKeyStore,
    b_keys: TestKeyStore,
}

fn note_deleted_on_b(server: &mut HarnessServer, folder: &ScratchFolder) -> NoteDeletedOnB {
    let a_library = folder.path().join("a.sqlite");
    let b_library = folder.path().join("b.sqlite");
    make_library_file(library_of_a_note_of_two_blocks(), &a_library).expect("A's library");
    make_library_file(Save::default(), &b_library).expect("B's library");
    let mut a_keys = TestKeyStore::default();
    let mut b_keys = a_keys.another_device();
    sync_library_file(&a_library, &mut a_keys, server.contract(), 1).expect("A starts a library");
    sync_library_file(&b_library, &mut b_keys, server.contract(), 2).expect("B joins it");
    let (b_storage, _b_part_work) = opened(&b_library);
    save(
        &b_storage,
        Save {
            notes_to_remove: vec![note_id()],
            blocks_to_remove: vec![block_id(1), block_id(2)],
            ..Save::default()
        },
    );
    drop(b_storage);
    NoteDeletedOnB {
        a_library,
        b_library,
        a_keys,
        b_keys,
    }
}

#[test]
fn an_edit_pushed_after_its_note_was_deleted_for_good_brings_back_the_whole_note() {
    let mut server = HarnessServer::default();
    let folder = ScratchFolder::new("tests/an-edit-pushed-against-a-tombstone").expect("a folder");
    let NoteDeletedOnB {
        a_library,
        b_library,
        mut a_keys,
        mut b_keys,
    } = note_deleted_on_b(&mut server, &folder);
    let (storage, part_work) = opened(&a_library);
    save(
        &storage,
        Save {
            blocks: vec![note_block(2, "Book the hall in May")],
            ..Save::default()
        },
    );

    let (mut engine, app_end) = DeviceEngine::new(part_work, 1);
    app_end
        .send(ToEngine::Foreground)
        .expect("the engine takes messages");
    engine
        .run_round_holding_the_first_push(
            server.contract(),
            &mut AppSide::Storage(&storage, &mut a_keys),
            &mut |server| sync_library_file(&b_library, &mut b_keys, server, 2),
        )
        .expect("A pulls, B deletes the note for good, and A pushes its edit");
    drop(engine);
    drop(storage);
    sync_library_file(&b_library, &mut b_keys, server.contract(), 2).expect("B syncs");
    sync_library_file(&a_library, &mut a_keys, server.contract(), 1).expect("A syncs");

    let whole_note = ["Plan the launch", "Book the hall in May"];
    assert_eq!(texts_of_the_note(&a_library), whole_note);
    assert_eq!(texts_of_the_note(&b_library), whole_note);
}

#[test]
fn a_note_brought_back_is_sent_whole_though_the_round_ends_before_its_push() {
    let mut server = HarnessServer::default();
    let folder =
        ScratchFolder::new("tests/a-note-brought-back-past-a-failed-push").expect("a folder");
    let NoteDeletedOnB {
        a_library,
        b_library,
        mut a_keys,
        mut b_keys,
    } = note_deleted_on_b(&mut server, &folder);
    let (storage, part_work) = opened(&a_library);
    save(
        &storage,
        Save {
            blocks: vec![note_block(2, "Book the hall in May")],
            ..Save::default()
        },
    );
    let (mut engine, app_end) = DeviceEngine::new(part_work, 1);
    app_end
        .send(ToEngine::Foreground)
        .expect("the engine takes messages");
    let a_pushes = Cell::new(None::<u32>);
    let mut second_push_unanswered = AnsweredBy::new(
        server.memory().expect("the in-memory server"),
    )
    .pushes(|server, signed, request| {
        a_pushes.set(a_pushes.get().map(|pushes| pushes + 1));
        if a_pushes.get() == Some(2) {
            return Err(ServerFailure::NoReply);
        }
        server.push(signed, request)
    });

    let done = engine
        .run_round_holding_the_first_push(
            &mut second_push_unanswered,
            &mut AppSide::Storage(&storage, &mut a_keys),
            &mut |server| {
                sync_library_file(&b_library, &mut b_keys, server, 2)?;
                a_pushes.set(Some(0));
                Ok(())
            },
        )
        .expect("A pushes its edit against the tombstone, and its next push is unanswered");
    drop(second_push_unanswered);
    drop(engine);
    drop(storage);
    sync_library_file(&a_library, &mut a_keys, server.contract(), 1).expect("A syncs again");
    sync_library_file(&b_library, &mut b_keys, server.contract(), 2).expect("B syncs");
    sync_library_file(&a_library, &mut a_keys, server.contract(), 1).expect("A syncs");

    assert_eq!(done.statuses, [SyncStatus::Offline], "{:?}", done.endings);
    let whole_note = ["Plan the launch", "Book the hall in May"];
    assert_eq!(texts_of_the_note(&a_library), whole_note);
    assert_eq!(texts_of_the_note(&b_library), whole_note);
}
