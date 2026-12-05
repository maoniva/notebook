use std::path::Path;

use host_test::TestKeyStore;
use notebook_model::{
    Block, BlockId, BlockParts, Id, Indent, Kind, NoteBlock, NoteId, NotebookId, OrderKey, Time,
};
use notebook_store::{NoteToPut, NotebookToPut, Save};
use notebook_test_support::sync_harness::{HarnessServer, sync_library_file};
use notebook_test_support::{LibraryRows, ScratchFolder, make_library_file};

use crate::opened_library::{opened, save};

const CREATED: i64 = 1_763_500_000_000;

fn id(bytes: [u8; 10]) -> Id {
    Id::new(Time::from_unix_millis(CREATED), bytes)
}

fn note_id() -> NoteId {
    NoteId::new(id([2, 0, 0, 0, 0, 0, 0, 0, 0, 0]))
}

fn block_id(number: u8) -> BlockId {
    BlockId::new(id([3, number, 0, 0, 0, 0, 0, 0, 0, 0]))
}

fn library_of_a_note_of_two_blocks() -> Save {
    let notebook = NotebookId::new(id([1, 0, 0, 0, 0, 0, 0, 0, 0, 0]));
    let first_key = OrderKey::between(None, None);
    let second_key = OrderKey::between(Some(&first_key), None);
    let block = |number, order_key, text: &str| NoteBlock {
        note: note_id(),
        block: Block::new(BlockParts {
            id: block_id(number),
            order_key,
            kind: Kind::Body,
            indent: Indent::new(0).expect("an indent"),
            text: text.to_owned(),
            spans: Vec::new(),
        })
        .expect("a block"),
    };
    Save {
        notebooks: vec![NotebookToPut {
            id: notebook,
            name: "Journal".to_owned(),
            created: Time::from_unix_millis(CREATED),
        }],
        notes: vec![NoteToPut {
            id: note_id(),
            notebook,
            created: Time::from_unix_millis(CREATED),
            modified: Time::from_unix_millis(CREATED),
            written: None,
            deleted: None,
        }],
        blocks: vec![block(1, first_key, "First"), block(2, second_key, "Second")],
        ..Save::default()
    }
}

fn remove_block(library_file: &Path, number: u8) {
    let (storage, _part_work) = opened(library_file);
    save(
        &storage,
        Save {
            blocks_to_remove: vec![block_id(number)],
            ..Save::default()
        },
    );
}

fn rows_of(library_file: &Path) -> LibraryRows {
    let (_storage, part_work) = opened(library_file);
    LibraryRows::read(&part_work).expect("the rows")
}

#[test]
fn a_note_whose_blocks_two_devices_removed_holds_one_empty_body_block_on_both() {
    let mut server = HarnessServer::default();
    let folder = ScratchFolder::new("tests/a-note-left-with-no-block").expect("a folder");
    let a_library = folder.path().join("a.sqlite");
    let b_library = folder.path().join("b.sqlite");
    make_library_file(library_of_a_note_of_two_blocks(), &a_library).expect("A's library");
    make_library_file(Save::default(), &b_library).expect("B's library");
    let mut a_keys = TestKeyStore::default();
    let mut b_keys = a_keys.another_device();
    sync_library_file(&a_library, &mut a_keys, server.contract(), 1).expect("A starts a library");
    sync_library_file(&b_library, &mut b_keys, server.contract(), 2).expect("B joins it");

    remove_block(&a_library, 1);
    remove_block(&b_library, 2);
    for _ in 0..2 {
        sync_library_file(&a_library, &mut a_keys, server.contract(), 1).expect("A syncs");
        sync_library_file(&b_library, &mut b_keys, server.contract(), 2).expect("B syncs");
    }

    let a_rows = rows_of(&a_library);
    let b_rows = rows_of(&b_library);
    for rows in [&a_rows, &b_rows] {
        assert_eq!(rows.live_note_without_a_block(), None);
        let [(note, blocks)] = rows.notes.as_slice() else {
            panic!("one note: {rows:?}");
        };
        assert_eq!(note.id, note_id());
        let [block] = blocks.as_slice() else {
            panic!("one block: {blocks:?}");
        };
        assert_eq!((block.kind(), block.text()), (Kind::Body, ""));
    }
    assert_eq!(a_rows.notes[0].1[0].id(), b_rows.notes[0].1[0].id());
}
