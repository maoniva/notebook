use std::path::Path;

use notebook_store::Save;
use notebook_sync_contract::SyncStatus;
use notebook_test_support::sync_harness::{
    AppSide, HarnessServer, RoundDone, RoundEnd, sync_library_file,
};
use sync_protocol::{ServerFailure, SyncServer};

use crate::answered_by::AnsweredBy;
use crate::notes::{block_id, library_of_a_note, note_block, note_id};
use crate::opened_library::{opened, rows_of};
use crate::two_devices::{TwoDevices, engine_in_foreground, save_to};

const WHOLE_NOTE: [&str; 2] = ["Plan the launch", "Book the hall in May"];

fn texts_of_the_note(library_file: &Path) -> Vec<String> {
    rows_of(library_file)
        .notes
        .iter()
        .filter(|(note, _)| note.id == note_id(0) && note.deleted.is_none())
        .flat_map(|(_, blocks)| blocks.iter().map(|block| block.text().to_owned()))
        .collect()
}

fn devices_where_b_deleted_the_note(server: &mut HarnessServer, folder: &str) -> TwoDevices {
    devices_where_b_deleted_a_note_of(server, folder, &["Plan the launch", "Book the hall"])
}

fn devices_where_b_deleted_a_note_of(
    server: &mut HarnessServer,
    folder: &str,
    texts: &[&str],
) -> TwoDevices {
    let library = library_of_a_note(texts);
    let blocks_to_remove = library
        .blocks
        .iter()
        .map(|block| block.block.id())
        .collect();
    let devices = TwoDevices::synced(server, folder, library);
    save_to(
        &devices.b_library,
        Save {
            notes_to_remove: vec![note_id(0)],
            blocks_to_remove,
            ..Save::default()
        },
    );
    devices
}

fn edit(library_file: &Path, number: u8, text: &str) {
    save_to(
        library_file,
        Save {
            blocks: vec![note_block(0, number, text)],
            ..Save::default()
        },
    );
}

#[derive(Default)]
struct ARound {
    end: Option<RoundEnd>,
    unanswered_push: Option<u32>,
    b_edit_before_the_second_push: Option<Save>,
}

fn a_round_after_b_syncs(
    server: &mut HarnessServer,
    devices: &mut TwoDevices,
    round: ARound,
) -> RoundDone {
    let TwoDevices {
        a_library,
        b_library,
        a_keys,
        b_keys,
        ..
    } = devices;
    let (storage, part_work) = opened(a_library);
    let (mut engine, _app_end) = engine_in_foreground(part_work, 1);
    let mut b_edit = round.b_edit_before_the_second_push;
    let mut a_pushes = 0;
    let mut answering = AnsweredBy::new(server.memory().expect("the in-memory server")).pushes(
        |server, signed, request| {
            a_pushes += 1;
            if a_pushes == 2
                && let Some(edit) = b_edit.take()
            {
                save_to(b_library, edit);
            }
            if a_pushes <= 2 {
                sync_library_file(b_library, b_keys, server, 2).expect("B syncs");
            }
            if Some(a_pushes) == round.unanswered_push {
                return Err(ServerFailure::NoReply);
            }
            server.push(signed, request)
        },
    );
    engine
        .run_round(
            &mut answering,
            &mut AppSide::Storage(&storage, a_keys),
            round.end.unwrap_or(RoundEnd::AtRest),
        )
        .expect("A's round runs")
}

#[test]
fn an_edit_pushed_after_its_note_was_deleted_for_good_brings_back_the_whole_note() {
    let mut server = HarnessServer::default();
    let mut devices =
        devices_where_b_deleted_the_note(&mut server, "tests/an-edit-pushed-against-a-tombstone");
    edit(&devices.a_library, 1, "Book the hall in May");

    a_round_after_b_syncs(&mut server, &mut devices, ARound::default());
    devices.b_syncs(&mut server);
    devices.a_syncs(&mut server);

    assert_eq!(texts_of_the_note(&devices.a_library), WHOLE_NOTE);
    assert_eq!(texts_of_the_note(&devices.b_library), WHOLE_NOTE);
}

#[test]
fn a_note_brought_back_is_sent_whole_though_the_round_ends_before_its_push() {
    let mut server = HarnessServer::default();
    let mut devices = devices_where_b_deleted_the_note(
        &mut server,
        "tests/a-note-brought-back-past-a-failed-push",
    );
    edit(&devices.a_library, 1, "Book the hall in May");

    let done = a_round_after_b_syncs(
        &mut server,
        &mut devices,
        ARound {
            unanswered_push: Some(2),
            ..ARound::default()
        },
    );
    devices.a_syncs(&mut server);
    devices.b_syncs(&mut server);
    devices.a_syncs(&mut server);

    assert_eq!(done.statuses, [SyncStatus::Offline]);
    assert_eq!(texts_of_the_note(&devices.a_library), WHOLE_NOTE);
    assert_eq!(texts_of_the_note(&devices.b_library), WHOLE_NOTE);
}

#[test]
fn a_note_brought_back_is_sent_whole_though_the_device_crashes_before_queueing_it() {
    let mut server = HarnessServer::default();
    let mut devices =
        devices_where_b_deleted_the_note(&mut server, "tests/a-note-brought-back-past-a-crash");
    edit(&devices.a_library, 1, "Book the hall in May");

    let done = a_round_after_b_syncs(
        &mut server,
        &mut devices,
        ARound {
            end: Some(RoundEnd::CrashBeforePartWork("QueueBesideTombstone")),
            ..ARound::default()
        },
    );
    devices.a_syncs(&mut server);
    devices.b_syncs(&mut server);
    devices.a_syncs(&mut server);

    assert!(done.crashed);
    assert_eq!(texts_of_the_note(&devices.a_library), WHOLE_NOTE);
    assert_eq!(texts_of_the_note(&devices.b_library), WHOLE_NOTE);
}

#[test]
fn an_edit_whose_note_was_deleted_for_good_before_it_was_pulled_brings_back_the_whole_note() {
    let mut server = HarnessServer::default();
    let mut devices =
        devices_where_b_deleted_the_note(&mut server, "tests/an-edit-pulling-its-notes-deletion");
    devices.b_syncs(&mut server);
    edit(&devices.a_library, 1, "Book the hall in May");

    devices.a_syncs(&mut server);
    devices.b_syncs(&mut server);

    assert_eq!(texts_of_the_note(&devices.a_library), WHOLE_NOTE);
    assert_eq!(texts_of_the_note(&devices.b_library), WHOLE_NOTE);
}

#[test]
fn a_block_brought_back_alone_leaves_the_rest_of_its_note_to_merge_as_before() {
    let mut server = HarnessServer::default();
    let mut devices = TwoDevices::synced(
        &mut server,
        "tests/a-block-brought-back-alone",
        library_of_a_note(&["Plan the launch", "Book the hall"]),
    );
    save_to(
        &devices.b_library,
        Save {
            blocks_to_remove: vec![block_id(0, 0)],
            ..Save::default()
        },
    );
    edit(&devices.a_library, 0, "Plan the launch in May");

    a_round_after_b_syncs(
        &mut server,
        &mut devices,
        ARound {
            b_edit_before_the_second_push: Some(Save {
                blocks: vec![note_block(0, 1, "Book the hall for 80")],
                ..Save::default()
            }),
            ..ARound::default()
        },
    );
    devices.b_syncs(&mut server);
    devices.a_syncs(&mut server);

    let merged = ["Plan the launch in May", "Book the hall for 80"];
    assert_eq!(texts_of_the_note(&devices.a_library), merged);
    assert_eq!(texts_of_the_note(&devices.b_library), merged);
}

#[test]
fn a_note_of_100_blocks_is_brought_back_at_most_64_records_to_a_piece_of_part_work() {
    let mut server = HarnessServer::default();
    let texts: Vec<String> = (0..100).map(|number| format!("Line {number}")).collect();
    let texts: Vec<&str> = texts.iter().map(String::as_str).collect();
    let mut devices = devices_where_b_deleted_a_note_of(
        &mut server,
        "tests/a-note-of-100-blocks-brought-back",
        &texts,
    );
    edit(&devices.a_library, 1, "Line 1, edited on A");

    let done = a_round_after_b_syncs(&mut server, &mut devices, ARound::default());
    devices.b_syncs(&mut server);

    assert_eq!(done.queued_beside_tombstones, [1, 64, 37]);
    assert_eq!(texts_of_the_note(&devices.b_library).len(), 100);
}
