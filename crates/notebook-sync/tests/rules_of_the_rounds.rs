use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

use host_test::TestKeyStore;
use notebook_store::{ContentId, RequestNumber, Save, Storage, StorageAnswer, StorageRequest};
use notebook_sync::{RoundEnding, RoundStep, SyncRounds};
use notebook_sync_contract::{SyncEngine, SyncStatus, ToApp, ToEngine};
use notebook_test_support::sync_harness::{AppSide, HarnessServer, HarnessSources, RoundEnd};
use notebook_test_support::{ScratchFolder, make_library_file};
use sync_protocol::{Cursor, ErrorReply, Generation, Sequence, ServerFailure, SyncServer};

use crate::answered_by::AnsweredBy;
use crate::notes::{block_id, library_of_notes, note_block};
use crate::opened_library::{opened, stored_cursor};
use crate::two_devices::{TwoDevices, engine_in_foreground, save_to};

fn app_refusing_a_block(
    app_end: SyncEngine,
    storage: Storage,
    refused_block: ContentId,
    stop: Arc<AtomicBool>,
) -> thread::JoinHandle<()> {
    thread::spawn(move || {
        let mut request = 100;
        while !stop.load(Ordering::Relaxed) {
            let Some(ToApp::RemoteChange {
                change,
                remote_change,
            }) = app_end.try_receive()
            else {
                thread::sleep(Duration::from_micros(100));
                continue;
            };
            let ids: Vec<_> = remote_change.items.iter().map(|item| item.id).collect();
            let refused = if ids.contains(&refused_block) {
                ids
            } else {
                request += 1;
                storage
                    .send(
                        RequestNumber(request),
                        StorageRequest::ApplyRemoteChange(Box::new(remote_change)),
                    )
                    .expect("the storage thread runs");
                match storage.wait_for_reply().map(|reply| reply.answer) {
                    Some(Ok(StorageAnswer::RemoteChangeWritten(written))) => written.refused,
                    other => panic!("the remote change is not written: {other:?}"),
                }
            };
            app_end
                .send(ToEngine::ChangeApplied { change, refused })
                .expect("the engine takes messages");
        }
    })
}

#[test]
fn rounds_rest_before_the_first_foreground_even_when_a_round_is_wanted() {
    let mut rounds = SyncRounds::new(HarnessSources::of_device(1));

    rounds.want_round();

    assert!(matches!(rounds.next_step(), RoundStep::Rest));
}

#[test]
fn a_round_refused_again_after_pulling_from_0_ends_unavailable() {
    let mut server = HarnessServer::default();
    let folder = ScratchFolder::new("tests/refused-twice-pulling-from-0").expect("a folder");
    let library_file = folder.path().join("a.sqlite");
    make_library_file(library_of_notes(&[1]), &library_file).expect("A's library");
    let mut keys = TestKeyStore::default();
    let (storage, part_work) = opened(&library_file);
    let (mut engine, _app_end) = engine_in_foreground(part_work, 1);
    engine
        .run_round(
            server.contract(),
            &mut AppSide::Storage(&storage, &mut keys),
            RoundEnd::AtRest,
        )
        .expect("A starts a library");
    let mut moving = AnsweredBy::new(server.memory().expect("the in-memory server")).pulls(
        |server, signed, request| {
            server.start_next_generation_by_hand(signed.library);
            server.pull(signed, request)
        },
    );

    let done = engine
        .run_round(
            &mut moving,
            &mut AppSide::Storage(&storage, &mut keys),
            RoundEnd::AtRest,
        )
        .expect("A's round is refused twice");

    assert_eq!(done.pulls, 2);
    assert_eq!(done.statuses, [SyncStatus::Unavailable]);
    assert!(matches!(
        done.endings[..],
        [RoundEnding::ServerFailed(ServerFailure::Refused(
            ErrorReply::GenerationMismatch { .. }
        ))]
    ));
}

#[test]
fn a_slice_refused_three_times_leaves_the_rest_of_its_page_to_store_no_cursor() {
    let mut server = HarnessServer::default();
    let mut devices = TwoDevices::synced(
        &mut server,
        "tests/a-slice-refused-three-times",
        library_of_notes(&[20]),
    );
    let (b_storage, b_part_work) = opened(&devices.b_library);
    let (mut engine, app_end) = engine_in_foreground(b_part_work.clone(), 2);
    engine
        .run_round(
            server.contract(),
            &mut AppSide::Storage(&b_storage, &mut devices.b_keys),
            RoundEnd::AtRest,
        )
        .expect("B's engine signs in");
    save_to(
        &devices.a_library,
        Save {
            blocks: (0..20)
                .map(|number| note_block(0, number, &format!("Block {number}, edited on A")))
                .collect(),
            ..Save::default()
        },
    );
    devices.a_syncs(&mut server);
    let part_work_times = engine.time_part_work();
    let stop = Arc::new(AtomicBool::new(false));
    let refused_block = ContentId::Block(block_id(0, 0));
    let app = app_refusing_a_block(app_end, b_storage, refused_block, Arc::clone(&stop));

    let done = engine
        .run_round(
            server.contract(),
            &mut AppSide::OnAnotherThread,
            RoundEnd::AtRest,
        )
        .expect("B pulls A's edits and its app refuses the first slice");
    stop.store(true, Ordering::Relaxed);
    app.join().expect("the app's thread ends");

    assert_eq!(done.remote_changes, [16, 16, 16, 4]);
    assert_eq!(
        stored_cursor(&b_part_work),
        Some(Cursor {
            generation: Generation::SMALLEST,
            seq: Sequence::new(22).expect("a sequence"),
            floor: Sequence::SMALLEST,
        })
    );
    assert!(
        !part_work_times
            .taken()
            .iter()
            .any(|(piece, _)| piece.kind == "WriteCursor")
    );
}

#[test]
fn a_device_with_20_152_records_queued_pushes_them_in_seven_rounds() {
    let mut server = HarnessServer::default();
    let folder = ScratchFolder::new("tests/pushing-20-152-records").expect("a folder");
    let library_file = folder.path().join("a.sqlite");
    let mut blocks_of_notes = vec![255; 78];
    blocks_of_notes.push(182);
    make_library_file(library_of_notes(&blocks_of_notes), &library_file).expect("A's library");
    let mut keys = TestKeyStore::default();
    let (storage, part_work) = opened(&library_file);
    let (mut engine, _app_end) = engine_in_foreground(part_work, 1);

    let done = engine
        .run_round(
            server.contract(),
            &mut AppSide::Storage(&storage, &mut keys),
            RoundEnd::AtRest,
        )
        .expect("A starts a library and pushes its 20,152 records");

    assert_eq!(done.records_pushed, 20_152);
    assert_eq!(done.endings, vec![RoundEnding::WithoutFailure; 7]);
}
