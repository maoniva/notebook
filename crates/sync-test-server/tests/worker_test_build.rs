use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use sync_protocol::{
    AdmissionCounterReply, AdmissionRequest, ChallengeReply, ChallengeRequest, ClaimRequest,
    ErrorReply, FetchReply, FetchRequest, LibraryId, LibraryReply, OkReply, PrepareReply,
    PullReply, PullRequest, PushReply, PushRequest, ServerAnswer, ServerFailure, SessionReply,
    SessionRequest, SignedIn, SocketEvent, SocketId, SyncServer, Timestamp,
};
use sync_test_server::contract::{ContractServer, WorkerTestBuild};

struct StubServer;

const fn not_found<T>() -> ServerAnswer<T> {
    Err(ServerFailure::Refused(ErrorReply::NotFound))
}

impl SyncServer for StubServer {
    fn claim(&mut self, _: LibraryId, _: &ClaimRequest) -> ServerAnswer<LibraryReply> {
        not_found()
    }

    fn admission_counter(&mut self, _: LibraryId) -> ServerAnswer<AdmissionCounterReply> {
        not_found()
    }

    fn admit(&mut self, _: LibraryId, _: &AdmissionRequest) -> ServerAnswer<AdmissionCounterReply> {
        not_found()
    }

    fn challenge(&mut self, _: LibraryId, _: &ChallengeRequest) -> ServerAnswer<ChallengeReply> {
        not_found()
    }

    fn session(&mut self, _: LibraryId, _: &SessionRequest) -> ServerAnswer<SessionReply> {
        not_found()
    }

    fn prepare(&mut self, _: SignedIn) -> ServerAnswer<PrepareReply> {
        not_found()
    }

    fn pull(&mut self, _: SignedIn, _: &PullRequest) -> ServerAnswer<PullReply> {
        not_found()
    }

    fn fetch_records(&mut self, _: SignedIn, _: &FetchRequest) -> ServerAnswer<FetchReply> {
        not_found()
    }

    fn push(&mut self, _: SignedIn, _: &PushRequest) -> ServerAnswer<PushReply> {
        not_found()
    }

    fn delete_library(&mut self, _: SignedIn) -> ServerAnswer<OkReply> {
        Err(ServerFailure::NoReply)
    }

    fn open_socket(&mut self, _: SignedIn) -> ServerAnswer<SocketId> {
        Ok(SocketId(7))
    }

    fn socket_events(&mut self, _: SocketId, _: Duration) -> Vec<SocketEvent> {
        Vec::new()
    }
}

const fn library() -> LibraryId {
    LibraryId::new([
        0x01, 0x9a, 0x7b, 0x3c, 0, 0, 0x70, 0, 0x80, 0, 0, 0, 0, 0, 0, 0x2a,
    ])
}

const fn signed() -> SignedIn {
    SignedIn {
        library: library(),
        token: sync_protocol::SessionToken::new([3; 32]),
    }
}

fn stub_build() -> (WorkerTestBuild<StubServer>, Rc<RefCell<Vec<String>>>) {
    let hooks_called = Rc::new(RefCell::new(Vec::new()));
    let recorded = Rc::clone(&hooks_called);
    let build = WorkerTestBuild::new(StubServer, move |path: &str| {
        recorded.borrow_mut().push(path.to_owned());
    });
    (build, hooks_called)
}

#[test]
fn a_lost_reply_loses_the_opening_of_a_socket_and_only_it() {
    let (mut build, _) = stub_build();
    build.lose_next_reply();

    let lost = build.open_socket(signed());
    let answered = build.open_socket(signed());

    assert_eq!(
        (lost, answered),
        (Err(ServerFailure::NoReply), Ok(SocketId(7)))
    );
}

#[test]
fn a_request_that_fails_in_sending_spends_the_lost_reply() {
    let (mut build, _) = stub_build();
    build.lose_next_reply();

    let unsent = build.delete_library(signed()).map(|_| ());
    let answered = build.open_socket(signed());

    assert_eq!(
        (unsent, answered),
        (Err(ServerFailure::NoReply), Ok(SocketId(7)))
    );
}

#[test]
fn the_knobs_call_the_test_builds_hooks() {
    let (mut build, hooks_called) = stub_build();

    build.set_clock(Timestamp::new(1_800_000_000_000).expect("a timestamp"));
    build.set_used_bytes(library(), 499_999_996);

    assert_eq!(
        *hooks_called.borrow(),
        [
            "/__test/clock/1800000000000",
            "/__test/used-bytes/AZp7PAAAcACAAAAAAAAAKg?bytes=499999996",
        ]
    );
}
