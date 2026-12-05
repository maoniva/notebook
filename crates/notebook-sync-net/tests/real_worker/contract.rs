use std::time::Duration;

use notebook_sync_net::{NetworkServer, PING_INTERVAL, SyncServerAddress};
use sync_protocol::{
    AdmissionCounterReply, AdmissionRequest, ChallengeReply, ChallengeRequest, ClaimRequest,
    FetchReply, FetchRequest, LibraryId, LibraryReply, OkReply, PrepareReply, PullReply,
    PullRequest, PushReply, PushRequest, ServerAnswer, ServerFailure, ServerFrame, SessionReply,
    SessionRequest, SignedIn, SocketEvent, SocketId, SyncServer, Timestamp,
};
use sync_test_server::contract::{ContractServer, EVERY_SCENARIO, founded_library};

use crate::real_worker::worker_address;

pub struct WorkerOverNetwork {
    server: NetworkServer,
    address: String,
    lose_next_reply: bool,
}

impl WorkerOverNetwork {
    pub fn new() -> Self {
        Self::with_ping_interval(PING_INTERVAL)
    }

    /// The Worker over the network, whose sockets ping each time `ping_interval` passes.
    pub fn with_ping_interval(ping_interval: Duration) -> Self {
        let address = worker_address();
        Self {
            server: NetworkServer::with_ping_interval(
                SyncServerAddress::parse(&address).expect("the Worker's address"),
                ping_interval,
            ),
            address: address.trim_end_matches('/').to_owned(),
            lose_next_reply: false,
        }
    }

    fn control(&self, path: &str) {
        let reply = ureq::get(format!("{}{path}", self.address))
            .call()
            .unwrap_or_else(|failure| panic!("the Worker's test hook {path}: {failure}"));
        assert_eq!(
            reply.status().as_u16(),
            204,
            "the Worker's test hook {path}"
        );
    }

    fn answered<T>(&mut self, answer: ServerAnswer<T>) -> ServerAnswer<T> {
        if std::mem::take(&mut self.lose_next_reply) {
            return Err(ServerFailure::NoReply);
        }
        answer
    }
}

impl SyncServer for WorkerOverNetwork {
    fn claim(&mut self, library: LibraryId, request: &ClaimRequest) -> ServerAnswer<LibraryReply> {
        let answer = self.server.claim(library, request);
        self.answered(answer)
    }

    fn admission_counter(&mut self, library: LibraryId) -> ServerAnswer<AdmissionCounterReply> {
        let answer = self.server.admission_counter(library);
        self.answered(answer)
    }

    fn admit(
        &mut self,
        library: LibraryId,
        request: &AdmissionRequest,
    ) -> ServerAnswer<AdmissionCounterReply> {
        let answer = self.server.admit(library, request);
        self.answered(answer)
    }

    fn challenge(
        &mut self,
        library: LibraryId,
        request: &ChallengeRequest,
    ) -> ServerAnswer<ChallengeReply> {
        let answer = self.server.challenge(library, request);
        self.answered(answer)
    }

    fn session(
        &mut self,
        library: LibraryId,
        request: &SessionRequest,
    ) -> ServerAnswer<SessionReply> {
        let answer = self.server.session(library, request);
        self.answered(answer)
    }

    fn prepare(&mut self, signed: SignedIn) -> ServerAnswer<PrepareReply> {
        let answer = self.server.prepare(signed);
        self.answered(answer)
    }

    fn pull(&mut self, signed: SignedIn, request: &PullRequest) -> ServerAnswer<PullReply> {
        let answer = self.server.pull(signed, request);
        self.answered(answer)
    }

    fn fetch_records(
        &mut self,
        signed: SignedIn,
        request: &FetchRequest,
    ) -> ServerAnswer<FetchReply> {
        let answer = self.server.fetch_records(signed, request);
        self.answered(answer)
    }

    fn push(&mut self, signed: SignedIn, request: &PushRequest) -> ServerAnswer<PushReply> {
        let answer = self.server.push(signed, request);
        self.answered(answer)
    }

    fn delete_library(&mut self, signed: SignedIn) -> ServerAnswer<OkReply> {
        let answer = self.server.delete_library(signed);
        self.answered(answer)
    }

    fn open_socket(&mut self, signed: SignedIn) -> ServerAnswer<SocketId> {
        let answer = self.server.open_socket(signed);
        self.answered(answer)
    }

    fn socket_events(&mut self, socket: SocketId, wait: Duration) -> Vec<SocketEvent> {
        self.server.socket_events(socket, wait)
    }
}

impl ContractServer for WorkerOverNetwork {
    fn set_clock(&mut self, now: Timestamp) {
        self.control(&format!("/__test/clock/{}", now.get()));
    }

    fn lose_next_reply(&mut self) {
        self.lose_next_reply = true;
    }

    fn set_used_bytes(&mut self, library: LibraryId, bytes: u64) {
        self.control(&format!(
            "/__test/used-bytes/{}?bytes={bytes}",
            library.to_text()
        ));
    }
}

#[test]
fn the_network_client_keeps_every_contract_scenario_with_the_worker() {
    for (name, scenario) in EVERY_SCENARIO {
        let mut server = WorkerOverNetwork::new();
        let ran = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| scenario(&mut server)));
        assert!(ran.is_ok(), "{name} failed through the network client");
    }
}

/// No scenario uses this library, so the test of the ping meets none of theirs.
const PING_LIBRARY: u8 = 200;

#[test]
fn a_socket_that_pings_every_200_ms_stays_open_across_several_pings() {
    let mut server = WorkerOverNetwork::with_ping_interval(Duration::from_millis(200));
    let signed = founded_library(&mut server, PING_LIBRARY);
    let socket = server.open_socket(signed).expect("the socket opens");
    let mut events = Vec::new();
    for _ in 0..10 {
        events.extend(server.socket_events(socket, Duration::from_millis(100)));
    }
    assert!(
        events
            .iter()
            .all(|event| matches!(event, SocketEvent::Frame(ServerFrame::Ready { .. }))),
        "{events:?}"
    );
}
