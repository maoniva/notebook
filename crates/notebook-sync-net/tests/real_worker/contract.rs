use std::net::TcpStream;
use std::time::Duration;

use notebook_sync_net::{NetworkServer, SyncServerAddress};
use sync_protocol::{
    AdmissionCounterReply, AdmissionRequest, ChallengeReply, ChallengeRequest, ClaimRequest,
    ClientFrame, FetchReply, FetchRequest, LibraryAction, LibraryId, LibraryReply, OkReply,
    PING_FRAME, PONG_FRAME, PrepareReply, PullReply, PullRequest, PushReply, PushRequest, Route,
    ServerAnswer, ServerFailure, SessionReply, SessionRequest, SignedIn, SocketEvent, SocketId,
    SyncServer, Timestamp, to_json,
};
use sync_test_server::contract::{ContractServer, EVERY_SCENARIO, founded_library};
use tungstenite::stream::MaybeTlsStream;
use tungstenite::{Message, WebSocket};

use crate::real_worker::worker_address;

pub struct WorkerOverNetwork {
    server: NetworkServer,
    address: String,
    lose_next_reply: bool,
}

impl WorkerOverNetwork {
    pub fn new() -> Self {
        let address = worker_address();
        Self {
            server: NetworkServer::new(
                SyncServerAddress::parse(&address).expect("the Worker's address"),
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

const LIBRARY_NO_SCENARIO_USES: u8 = 200;

fn next_text(socket: &mut WebSocket<MaybeTlsStream<TcpStream>>) -> String {
    loop {
        match socket.read().expect("a frame within 5 s") {
            Message::Text(text) => return text.as_str().to_owned(),
            Message::Close(frame) => panic!("the Worker closed the socket: {frame:?}"),
            _ => {}
        }
    }
}

#[test]
fn the_worker_answers_the_device_s_ping_with_the_pong_the_device_swallows() {
    let signed = founded_library(&mut WorkerOverNetwork::new(), LIBRARY_NO_SCENARIO_USES);
    let path = Route::Library {
        library: signed.library,
        action: LibraryAction::Socket,
    }
    .endpoint()
    .path;
    let url = SyncServerAddress::parse(&worker_address())
        .expect("the Worker's address")
        .socket_url(&path);
    let (mut socket, _upgraded) = tungstenite::connect(url).expect("the socket opens");
    if let MaybeTlsStream::Plain(stream) = socket.get_mut() {
        stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .expect("a read timeout");
    }
    socket
        .send(Message::text(to_json(&ClientFrame::Hello {
            token: signed.token,
        })))
        .expect("the hello is sent");
    let ready = next_text(&mut socket);
    assert!(ready.starts_with(r#"{"type":"ready","#), "{ready}");

    socket
        .send(Message::text(PING_FRAME))
        .expect("the ping is sent");
    assert_eq!(next_text(&mut socket), PONG_FRAME);
}
