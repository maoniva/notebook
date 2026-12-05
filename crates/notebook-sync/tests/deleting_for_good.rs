use host_test::TestKeyStore;
use notebook_model::NoteId;
use notebook_store::Save;
use notebook_test_support::sync_harness::{HarnessServer, sync_library_file};
use notebook_test_support::{ScratchFolder, make_library_file};
use sync_protocol::Timestamp;

use crate::notes::{block_id, library_of_notes, note_block, note_id};
use crate::opened_library::rows_of;
use crate::two_devices::{TwoDevices, save_to};

const NINETY_ONE_DAYS_AFTER_THE_HARNESS_START: u64 = 1_807_862_400_000;

fn note_ids(library_file: &std::path::Path) -> Vec<NoteId> {
    rows_of(library_file)
        .notes
        .iter()
        .map(|(note, _)| note.id)
        .collect()
}

#[test]
fn a_note_deleted_for_good_stays_deleted_when_a_device_joins_with_a_file_from_before() {
    let mut server = HarnessServer::default();
    let folder = ScratchFolder::new("tests/deleted-for-good-then-a-file-from-before-joins")
        .expect("a folder");
    let a_library = folder.path().join("a.sqlite");
    make_library_file(library_of_notes(&[2, 1]), &a_library).expect("A's library");
    let mut a_keys = TestKeyStore::default();
    sync_library_file(&a_library, &mut a_keys, server.contract(), 1).expect("A starts a library");
    let b_library = folder.path().join("b.sqlite");
    std::fs::copy(&a_library, &b_library).expect("A's library file is copied");
    save_to(
        &a_library,
        Save {
            notes_to_remove: vec![note_id(0)],
            blocks_to_remove: vec![block_id(0, 0), block_id(0, 1)],
            ..Save::default()
        },
    );
    sync_library_file(&a_library, &mut a_keys, server.contract(), 1).expect("A deletes note 0");
    let mut b_keys = a_keys.another_device();

    sync_library_file(&b_library, &mut b_keys, server.contract(), 2)
        .expect("B joins with the copy");
    sync_library_file(&a_library, &mut a_keys, server.contract(), 1).expect("A syncs");

    assert_eq!(note_ids(&a_library), [note_id(1)]);
    assert_eq!(note_ids(&b_library), [note_id(1)]);
}

fn texts_of_note(library_file: &std::path::Path, note: NoteId) -> Vec<String> {
    rows_of(library_file)
        .notes
        .iter()
        .filter(|(stored, _)| stored.id == note)
        .flat_map(|(_, blocks)| blocks.iter().map(|block| block.text().to_owned()))
        .collect()
}

#[test]
fn a_note_of_70_blocks_deleted_for_good_while_a_device_away_past_the_tombstones_edits_one_comes_back_whole()
 {
    let mut server = HarnessServer::default();
    let mut devices = TwoDevices::synced(
        &mut server,
        "tests/deleted-for-good-while-away-past-the-tombstones",
        library_of_notes(&[70, 1]),
    );
    save_to(
        &devices.a_library,
        Save {
            notes_to_remove: vec![note_id(0)],
            blocks_to_remove: (0..70).map(|number| block_id(0, number)).collect(),
            ..Save::default()
        },
    );
    devices.a_syncs(&mut server);
    server
        .contract()
        .set_clock(Timestamp::new(NINETY_ONE_DAYS_AFTER_THE_HARNESS_START).expect("a timestamp"));
    save_to(
        &devices.a_library,
        Save {
            blocks: vec![note_block(1, 0, "Block 0 of note 1, edited on A")],
            ..Save::default()
        },
    );
    devices.a_syncs(&mut server);
    save_to(
        &devices.b_library,
        Save {
            blocks: vec![note_block(0, 5, "Block 5 of note 0, edited on B")],
            ..Save::default()
        },
    );

    devices.b_syncs(&mut server);
    devices.a_syncs(&mut server);

    let mut whole_note: Vec<_> = (0..70)
        .map(|number| format!("Block {number} of note 0"))
        .collect();
    whole_note[5] = "Block 5 of note 0, edited on B".to_owned();
    assert_eq!(texts_of_note(&devices.b_library, note_id(0)), whole_note);
    assert_eq!(texts_of_note(&devices.a_library, note_id(0)), whole_note);
}
