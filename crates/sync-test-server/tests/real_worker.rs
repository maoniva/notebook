mod http;
mod socket;

use std::time::Duration;

use serde::Serialize;
use serde::de::DeserializeOwned;
use sync_protocol::{
    AdmissionCounterReply, AdmissionRequest, ChallengeReply, ChallengeRequest, ClaimRequest,
    FetchReply, FetchRequest, LibraryAction, LibraryId, LibraryReply, OkReply, PrepareReply,
    PullReply, PullRequest, PushReply, PushRequest, Route, ServerAnswer, ServerFailure,
    SessionReply, SessionRequest, SessionToken, SignedIn, SocketEvent, SocketId, SyncServer,
    Timestamp, to_json,
};
use sync_test_server::contract::ContractServer;

use crate::contract_scenarios;
use crate::real_worker::socket::WorkerSocket;

const WORKER_VARIABLE: &str = "NOTEBOOK_SYNC_WORKER";

struct WorkerServer {
    address: String,
    lose_next_reply: bool,
    sockets: Vec<WorkerSocket>,
}

fn worker_server() -> WorkerServer {
    let base = std::env::var(WORKER_VARIABLE).unwrap_or_else(|_| {
        panic!("{WORKER_VARIABLE} names no Worker; run these through `livetree task sync-worker`")
    });
    let address = base
        .strip_prefix("http://")
        .unwrap_or(&base)
        .trim_end_matches('/');
    WorkerServer {
        address: address.to_owned(),
        lose_next_reply: false,
        sockets: Vec::new(),
    }
}

contract_scenarios!(worker_server());

impl WorkerServer {
    fn control(&self, path: &str) {
        let head = http::head("GET", &self.address, path, None);
        let reply = http::send(&self.address, &head, None)
            .unwrap_or_else(|failure| panic!("the Worker's test hook {path}: {failure:?}"));
        assert_eq!(
            reply.status, 204,
            "the Worker's test hook {path}: {}",
            reply.body
        );
    }

    fn request<T: DeserializeOwned>(
        &mut self,
        (library, action): (LibraryId, LibraryAction),
        token: Option<SessionToken>,
        body: Option<&str>,
    ) -> ServerAnswer<T> {
        let endpoint = Route::Library { library, action }.endpoint();
        let head = http::head(
            endpoint.method.as_str(),
            &self.address,
            &endpoint.path,
            token,
        );
        let reply = http::send(&self.address, &head, body)?;
        if std::mem::take(&mut self.lose_next_reply) {
            return Err(ServerFailure::NoReply);
        }
        http::answer(&reply)
    }

    fn post<B: Serialize, T: DeserializeOwned>(
        &mut self,
        library: LibraryId,
        action: LibraryAction,
        body: &B,
    ) -> ServerAnswer<T> {
        self.request((library, action), None, Some(&to_json(body)))
    }

    fn signed<B: Serialize, T: DeserializeOwned>(
        &mut self,
        signed: SignedIn,
        action: LibraryAction,
        body: Option<&B>,
    ) -> ServerAnswer<T> {
        let body = body.map(to_json);
        self.request(
            (signed.library, action),
            Some(signed.token),
            body.as_deref(),
        )
    }
}

impl SyncServer for WorkerServer {
    fn claim(&mut self, library: LibraryId, request: &ClaimRequest) -> ServerAnswer<LibraryReply> {
        self.post(library, LibraryAction::Claim, request)
    }

    fn admission_counter(&mut self, library: LibraryId) -> ServerAnswer<AdmissionCounterReply> {
        self.request((library, LibraryAction::RecoveryCounter), None, None)
    }

    fn admit(
        &mut self,
        library: LibraryId,
        request: &AdmissionRequest,
    ) -> ServerAnswer<AdmissionCounterReply> {
        self.post(library, LibraryAction::Recover, request)
    }

    fn challenge(
        &mut self,
        library: LibraryId,
        request: &ChallengeRequest,
    ) -> ServerAnswer<ChallengeReply> {
        self.post(library, LibraryAction::Challenge, request)
    }

    fn session(
        &mut self,
        library: LibraryId,
        request: &SessionRequest,
    ) -> ServerAnswer<SessionReply> {
        self.post(library, LibraryAction::Session, request)
    }

    fn prepare(&mut self, signed: SignedIn) -> ServerAnswer<PrepareReply> {
        self.signed::<(), _>(signed, LibraryAction::Prepare, None)
    }

    fn pull(&mut self, signed: SignedIn, request: &PullRequest) -> ServerAnswer<PullReply> {
        self.signed(signed, LibraryAction::Pull, Some(request))
    }

    fn fetch_records(
        &mut self,
        signed: SignedIn,
        request: &FetchRequest,
    ) -> ServerAnswer<FetchReply> {
        self.signed(signed, LibraryAction::FetchRecords, Some(request))
    }

    fn push(&mut self, signed: SignedIn, request: &PushRequest) -> ServerAnswer<PushReply> {
        self.signed(signed, LibraryAction::Push, Some(request))
    }

    fn delete_library(&mut self, signed: SignedIn) -> ServerAnswer<OkReply> {
        self.signed::<(), _>(signed, LibraryAction::Delete, None)
    }

    fn open_socket(&mut self, signed: SignedIn) -> ServerAnswer<SocketId> {
        let path = Route::Library {
            library: signed.library,
            action: LibraryAction::Socket,
        }
        .endpoint()
        .path;
        let socket = WorkerSocket::open(&self.address, &path, signed.token)?;
        self.sockets.push(socket);
        Ok(SocketId(self.sockets.len() as u64 - 1))
    }

    fn socket_events(&mut self, socket: SocketId, wait: Duration) -> Vec<SocketEvent> {
        usize::try_from(socket.0)
            .ok()
            .and_then(|index| self.sockets.get_mut(index))
            .map(|socket| socket.events(wait))
            .unwrap_or_default()
    }
}

impl ContractServer for WorkerServer {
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
