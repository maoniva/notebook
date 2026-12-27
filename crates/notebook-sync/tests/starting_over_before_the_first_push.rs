use notebook_model::NoteBlock;
use notebook_store::{ContentId, Save};
use notebook_sync::SyncPartWork;
use notebook_test_support::sync_harness::{HarnessServer, RoundEnd};
use sync_protocol::Timestamp;

use crate::notes::{block_id, library_of, library_of_notes, note_block, note_id, note_of_blocks};
use crate::opened_library::{opened, queued_records, rows_of};
use crate::support::NINETY_ONE_DAYS_AFTER_THE_HARNESS_START;
use crate::sync_file_part::leave_as_version_4_of_the_sync_part;
use crate::two_devices::{TwoDevices, save_to};

fn start_next_generation(server: &mut HarnessServer) {
    let memory = server.memory().expect("the in-memory server");
    for library in memory.active_libraries() {
        memory.start_next_generation_by_hand(library);
    }
}

#[test]
fn a_device_that_joined_keeps_and_pushes_its_notes_when_the_next_generation_starts_before_it_pushed()
 {
    let mut server = HarnessServer::default();
    let mut devices = TwoDevices::with_b_crashed_after_joining(
        &mut server,
        "tests/next-generation-between-joining-and-pushing",
        Save::default(),
        library_of_notes(&[1]),
        "ReadCursor",
    );
    start_next_generation(&mut server);

    devices.b_syncs(&mut server);
    devices.a_syncs(&mut server);

    devices.assert_both_hold("Block 0 of note 0");
}

#[test]
fn a_device_that_joined_keeps_and_pushes_its_notes_when_its_cursor_expires_before_it_pushed() {
    let mut server = HarnessServer::default();
    let mut devices = TwoDevices::with_b_crashed_after_joining(
        &mut server,
        "tests/expired-cursor-between-joining-and-pushing",
        library_of(note_of_blocks(
            5,
            ["Kept on A".to_owned(), "Deleted on A".to_owned()],
        )),
        library_of_notes(&[1]),
        "ReadChangeQueue",
    );
    let removed = Save {
        blocks_to_remove: vec![block_id(5, 1)],
        ..Save::default()
    };
    a_removes_and_edits_91_days_later_so_the_server_forgets(
        &mut devices,
        &mut server,
        removed,
        note_block(5, 0, "Edited"),
    );

    let done = devices.b_runs_a_round(&mut server, RoundEnd::AtRest);
    devices.a_syncs(&mut server);

    assert!(done.part_work.iter().any(|work| matches!(
        work,
        SyncPartWork::StartPullFromStart {
            forget_versions: false,
            ..
        }
    )));
    devices.assert_both_hold("Block 0 of note 0");
    devices.assert_both_hold("Edited");
    assert!(!rows_of(&devices.b_library).live_note_holds("Deleted on A"));
}

fn a_removes_and_edits_91_days_later_so_the_server_forgets(
    devices: &mut TwoDevices,
    server: &mut HarnessServer,
    removed: Save,
    edit: NoteBlock,
) {
    save_to(&devices.a_library, removed);
    devices.a_syncs(server);
    server
        .contract()
        .set_clock(Timestamp::new(NINETY_ONE_DAYS_AFTER_THE_HARNESS_START).expect("a timestamp"));
    let edited = Save {
        blocks: vec![edit],
        ..Save::default()
    };
    save_to(&devices.a_library, edited);
    devices.a_syncs(server);
}

fn a_deletes_note_1_and_the_server_forgets_it(
    devices: &mut TwoDevices,
    server: &mut HarnessServer,
) {
    let removed = Save {
        notes_to_remove: vec![note_id(1)],
        blocks_to_remove: vec![block_id(1, 0)],
        ..Save::default()
    };
    a_removes_and_edits_91_days_later_so_the_server_forgets(
        devices,
        server,
        removed,
        note_block(0, 0, "Edited"),
    );
}

fn assert_note_1_is_gone_from_both(devices: &TwoDevices) {
    for library_file in [&devices.a_library, &devices.b_library] {
        let rows = rows_of(library_file);
        let notes: Vec<_> = rows.notes.iter().map(|(note, _)| note.id).collect();
        assert_eq!(notes, [note_id(0)]);
        assert!(rows.live_note_holds("Edited"));
        let (_storage, part_work) = opened(library_file);
        assert_eq!(queued_records(&part_work), [] as [ContentId; 0]);
    }
}

#[test]
fn a_note_deleted_on_the_server_is_removed_when_a_second_generation_starts_before_the_firsts_pull_ended()
 {
    let mut server = HarnessServer::default();
    let mut devices = TwoDevices::synced(
        &mut server,
        "tests/deleted-between-two-next-generations",
        library_of_notes(&[1, 1]),
    );
    start_next_generation(&mut server);
    devices.b_crashes_before(&mut server, "ReadForMerge");
    a_deletes_note_1_and_the_server_forgets_it(&mut devices, &mut server);
    start_next_generation(&mut server);

    devices.b_syncs(&mut server);
    devices.a_syncs(&mut server);

    assert_note_1_is_gone_from_both(&devices);
}

#[test]
fn a_note_a_joining_device_saw_on_the_server_is_removed_once_it_is_deleted_there() {
    let mut server = HarnessServer::default();
    let mut devices = TwoDevices::with_b_crashed_after_joining(
        &mut server,
        "tests/deleted-after-a-joining-device-saw-it",
        library_of_notes(&[1, 1]),
        library_of_notes(&[1, 1]),
        "ReadForMerge",
    );
    a_deletes_note_1_and_the_server_forgets_it(&mut devices, &mut server);
    start_next_generation(&mut server);

    devices.b_syncs(&mut server);
    devices.a_syncs(&mut server);

    assert_note_1_is_gone_from_both(&devices);
}

#[test]
fn a_device_updated_while_it_pulls_the_next_generation_keeps_and_pushes_the_notes_it_never_pushed()
{
    let mut server = HarnessServer::default();
    let mut devices = TwoDevices::with_b_crashed_after_joining(
        &mut server,
        "tests/updated-while-pulling-the-next-generation",
        Save::default(),
        library_of_notes(&[1]),
        "ReadCursor",
    );
    start_next_generation(&mut server);
    devices.b_crashes_before(&mut server, "ReadUnconfirmed");
    leave_as_version_4_of_the_sync_part(&devices.b_library);

    devices.b_syncs(&mut server);
    devices.a_syncs(&mut server);

    devices.assert_both_hold("Block 0 of note 0");
}

#[test]
fn a_device_updated_while_it_pulls_the_next_generation_removes_a_note_deleted_on_the_server() {
    let mut server = HarnessServer::default();
    let mut devices = TwoDevices::synced(
        &mut server,
        "tests/updated-while-pulling-a-deletion",
        library_of_notes(&[1, 1]),
    );
    a_deletes_note_1_and_the_server_forgets_it(&mut devices, &mut server);
    start_next_generation(&mut server);
    devices.b_crashes_before(&mut server, "ReadUnconfirmed");
    leave_as_version_4_of_the_sync_part(&devices.b_library);

    devices.b_syncs(&mut server);
    devices.a_syncs(&mut server);

    assert_note_1_is_gone_from_both(&devices);
}

#[test]
fn a_device_that_joined_with_70_notes_keeps_them_all_when_the_next_generation_starts() {
    let mut server = HarnessServer::default();
    let mut devices = TwoDevices::with_b_crashed_after_joining(
        &mut server,
        "tests/next-generation-before-pushing-70-notes",
        Save::default(),
        library_of_notes(&[1; 70]),
        "ReadCursor",
    );
    start_next_generation(&mut server);

    devices.b_syncs(&mut server);
    devices.a_syncs(&mut server);

    for library_file in [&devices.a_library, &devices.b_library] {
        assert_eq!(rows_of(library_file).notes.len(), 70);
    }
    devices.assert_both_hold("Block 0 of note 69");
}

#[test]
fn a_block_never_pushed_goes_with_its_note_when_the_server_held_the_note_and_deleted_it() {
    let mut server = HarnessServer::default();
    let mut devices = TwoDevices::with_b_crashed_after_joining(
        &mut server,
        "tests/never-pushed-block-of-a-deleted-note",
        library_of_notes(&[1, 1]),
        library_of_notes(&[1, 2]),
        "ReadForMerge",
    );
    let queued_on_b = {
        let (_storage, part_work) = opened(&devices.b_library);
        queued_records(&part_work)
    };
    assert!(queued_on_b.contains(&ContentId::Block(block_id(1, 1))));
    a_deletes_note_1_and_the_server_forgets_it(&mut devices, &mut server);
    start_next_generation(&mut server);

    devices.b_syncs(&mut server);
    devices.a_syncs(&mut server);

    assert_note_1_is_gone_from_both(&devices);
}
