use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use host_test::TestKeyStore;
use notebook_model::{
    Block, BlockId, BlockParts, Id, Indent, Kind, NoteBlock, NoteId, NotebookId, OrderKey, Time,
};
use notebook_store::{NoteToPut, NotebookToPut, PartWorkSender, Save};
use notebook_sync::{
    PartWorkAnswer, RoundEnding, RoundStep, SyncPartWork, SyncPartWorkJob, SyncRounds,
};
use notebook_sync_contract::{SyncEngine, SyncStatus, ToApp, ToEngine};
use notebook_test_support::sync_harness::{
    AppSide, DeviceEngine, HarnessServer, HarnessSources, RoundEnd, sync_library_file,
};
use notebook_test_support::{ScratchFolder, make_library_file};
use sync_protocol::{
    AdmissionCounterReply, AdmissionRequest, ChallengeReply, ChallengeRequest, ClaimRequest,
    Cursor, ErrorReply, FetchReply, FetchRequest, LibraryId, LibraryReply, OkReply, PrepareReply,
    PullReply, PullRequest, PushReply, PushRequest, ServerAnswer, ServerFailure, SessionReply,
    SessionRequest, SignedIn, SocketEvent, SocketId, SyncServer, Timestamp,
};
use sync_test_server::MemoryServer;
use sync_test_server::contract::ContractServer;

use crate::support::{opened, save};

const CREATED: i64 = 1_763_500_000_000;

fn id(bytes: [u8; 10]) -> Id {
    Id::new(Time::from_unix_millis(CREATED), bytes)
}

fn notebook_id() -> NotebookId {
    NotebookId::new(id([1, 0, 0, 0, 0, 0, 0, 0, 0, 0]))
}

fn note_block(note: u8, number: u8, order_key: OrderKey, text: String) -> NoteBlock {
    NoteBlock {
        note: NoteId::new(id([2, note, 0, 0, 0, 0, 0, 0, 0, 0])),
        block: Block::new(BlockParts {
            id: BlockId::new(id([3, note, 0, number, 0, 0, 0, 0, 0, 0])),
            order_key,
            kind: Kind::Body,
            indent: Indent::new(0).expect("an indent"),
            text,
            spans: Vec::new(),
        })
        .expect("a block"),
    }
}

/// A library of one notebook whose notes hold as many blocks as `blocks_of_notes` says, each note's in turn.
fn library_of_notes(blocks_of_notes: &[u8]) -> Save {
    let mut save = Save {
        notebooks: vec![NotebookToPut {
            id: notebook_id(),
            name: "Notes".to_owned(),
            created: Time::from_unix_millis(CREATED),
        }],
        ..Save::default()
    };
    for (note, blocks) in (0..).zip(blocks_of_notes) {
        save.notes.push(NoteToPut {
            id: NoteId::new(id([2, note, 0, 0, 0, 0, 0, 0, 0, 0])),
            notebook: notebook_id(),
            created: Time::from_unix_millis(CREATED),
            modified: Time::from_unix_millis(CREATED),
            written: None,
            deleted: None,
        });
        let mut order_key: Option<OrderKey> = None;
        for number in 0..*blocks {
            let key = OrderKey::between(order_key.as_ref(), None);
            order_key = Some(key.clone());
            save.blocks.push(note_block(
                note,
                number,
                key,
                format!("Block {number} of note {note}"),
            ));
        }
    }
    save
}

fn stored_cursor(part_work: &PartWorkSender) -> Option<Cursor> {
    let (answer, answered) = mpsc::channel();
    part_work
        .send(Box::new(SyncPartWorkJob::new(
            SyncPartWork::ReadCursor,
            move |result| {
                let _taken = answer.send(result);
            },
        )))
        .expect("the storage thread runs");
    match answered.recv().expect("the part work is answered") {
        Ok(PartWorkAnswer::Cursor(cursor)) => cursor,
        other => panic!("the cursor is not read: {other:?}"),
    }
}

/// The in-memory server, but that it starts the library's next generation before every pull, so that each pull is
/// refused `generationMismatch`.
struct GenerationMovingBeforeEveryPull<'a>(&'a mut MemoryServer);

impl SyncServer for GenerationMovingBeforeEveryPull<'_> {
    fn claim(&mut self, library: LibraryId, request: &ClaimRequest) -> ServerAnswer<LibraryReply> {
        self.0.claim(library, request)
    }

    fn admission_counter(&mut self, library: LibraryId) -> ServerAnswer<AdmissionCounterReply> {
        self.0.admission_counter(library)
    }

    fn admit(
        &mut self,
        library: LibraryId,
        request: &AdmissionRequest,
    ) -> ServerAnswer<AdmissionCounterReply> {
        self.0.admit(library, request)
    }

    fn challenge(
        &mut self,
        library: LibraryId,
        request: &ChallengeRequest,
    ) -> ServerAnswer<ChallengeReply> {
        self.0.challenge(library, request)
    }

    fn session(
        &mut self,
        library: LibraryId,
        request: &SessionRequest,
    ) -> ServerAnswer<SessionReply> {
        self.0.session(library, request)
    }

    fn prepare(&mut self, signed: SignedIn) -> ServerAnswer<PrepareReply> {
        self.0.prepare(signed)
    }

    fn pull(&mut self, signed: SignedIn, request: &PullRequest) -> ServerAnswer<PullReply> {
        self.0.start_next_generation_by_hand(signed.library);
        self.0.pull(signed, request)
    }

    fn fetch_records(
        &mut self,
        signed: SignedIn,
        request: &FetchRequest,
    ) -> ServerAnswer<FetchReply> {
        self.0.fetch_records(signed, request)
    }

    fn push(&mut self, signed: SignedIn, request: &PushRequest) -> ServerAnswer<PushReply> {
        self.0.push(signed, request)
    }

    fn delete_library(&mut self, signed: SignedIn) -> ServerAnswer<OkReply> {
        self.0.delete_library(signed)
    }

    fn open_socket(&mut self, signed: SignedIn) -> ServerAnswer<SocketId> {
        self.0.open_socket(signed)
    }

    fn socket_events(&mut self, socket: SocketId, wait: Duration) -> Vec<SocketEvent> {
        self.0.socket_events(socket, wait)
    }
}

impl ContractServer for GenerationMovingBeforeEveryPull<'_> {
    fn set_clock(&mut self, now: Timestamp) {
        ContractServer::set_clock(self.0, now);
    }

    fn lose_next_reply(&mut self) {
        ContractServer::lose_next_reply(self.0);
    }

    fn set_used_bytes(&mut self, library: LibraryId, bytes: u64) {
        ContractServer::set_used_bytes(self.0, library, bytes);
    }
}

/// An app on another thread that refuses every item of every remote change, until it is stopped.
fn app_refusing_every_item(app_end: SyncEngine, stop: Arc<AtomicBool>) -> thread::JoinHandle<()> {
    thread::spawn(move || {
        while !stop.load(Ordering::Relaxed) {
            match app_end.try_receive() {
                Some(ToApp::RemoteChange {
                    change,
                    remote_change,
                }) => {
                    let refused = remote_change.items.iter().map(|item| item.id).collect();
                    app_end
                        .send(ToEngine::ChangeApplied { change, refused })
                        .expect("the engine takes messages");
                }
                Some(_) => {}
                None => thread::sleep(Duration::from_micros(100)),
            }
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
    let (mut engine, app_end) = DeviceEngine::new(part_work, 1);
    app_end
        .send(ToEngine::Foreground)
        .expect("the engine takes messages");
    engine
        .run_round(
            server.contract(),
            &mut AppSide::Storage(&storage, &mut keys),
            RoundEnd::AtRest,
        )
        .expect("A starts a library");
    let mut moving =
        GenerationMovingBeforeEveryPull(server.memory().expect("the in-memory server"));

    let done = engine
        .run_round(
            &mut moving,
            &mut AppSide::Storage(&storage, &mut keys),
            RoundEnd::AtRest,
        )
        .expect("A's round is refused twice");

    assert_eq!(
        (done.pulls, &done.statuses[..]),
        (2, &[SyncStatus::Unavailable][..])
    );
    assert!(matches!(
        done.endings[..],
        [RoundEnding::ServerFailed(ServerFailure::Refused(
            ErrorReply::GenerationMismatch { .. }
        ))]
    ));
}

#[test]
fn a_slice_refused_three_times_waits_for_the_next_round_and_stores_no_cursor() {
    let mut server = HarnessServer::default();
    let folder = ScratchFolder::new("tests/a-slice-refused-three-times").expect("a folder");
    let a_library = folder.path().join("a.sqlite");
    let b_library = folder.path().join("b.sqlite");
    make_library_file(library_of_notes(&[1]), &a_library).expect("A's library");
    make_library_file(Save::default(), &b_library).expect("B's library");
    let mut a_keys = TestKeyStore::default();
    let mut b_keys = a_keys.another_device();
    sync_library_file(&a_library, &mut a_keys, server.contract(), 1).expect("A starts a library");
    let (b_storage, b_part_work) = opened(&b_library);
    let (mut engine, app_end) = DeviceEngine::new(b_part_work.clone(), 2);
    app_end
        .send(ToEngine::Foreground)
        .expect("the engine takes messages");
    engine
        .run_round(
            server.contract(),
            &mut AppSide::Storage(&b_storage, &mut b_keys),
            RoundEnd::AtRest,
        )
        .expect("B joins A's library");
    {
        let (a_storage, _a_part_work) = opened(&a_library);
        save(
            &a_storage,
            Save {
                blocks: vec![note_block(
                    0,
                    0,
                    OrderKey::between(None, None),
                    "Edited on A".to_owned(),
                )],
                ..Save::default()
            },
        );
    }
    sync_library_file(&a_library, &mut a_keys, server.contract(), 1).expect("A pushes its edit");
    let cursor_before = stored_cursor(&b_part_work);
    let part_work_times = engine.time_part_work();
    let stop = Arc::new(AtomicBool::new(false));
    let app = app_refusing_every_item(app_end, Arc::clone(&stop));

    let done = engine
        .run_round(
            server.contract(),
            &mut AppSide::OnAnotherThread,
            RoundEnd::AtRest,
        )
        .expect("B pulls A's edit and its app refuses it");
    stop.store(true, Ordering::Relaxed);
    app.join().expect("the app's thread ends");

    assert_eq!(done.remote_changes, [1, 1, 1]);
    assert_eq!(stored_cursor(&b_part_work), cursor_before);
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
    let (mut engine, app_end) = DeviceEngine::new(part_work, 1);
    app_end
        .send(ToEngine::Foreground)
        .expect("the engine takes messages");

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
