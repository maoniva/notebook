use std::time::Duration;

use sync_protocol::{
    AdmissionCounterReply, AdmissionRequest, ChallengeReply, ChallengeRequest, ClaimRequest,
    FetchReply, FetchRequest, LibraryId, LibraryReply, OkReply, PrepareReply, PullReply,
    PullRequest, PushReply, PushRequest, ServerAnswer, SessionReply, SessionRequest, SignedIn,
    SocketEvent, SocketId, SyncServer, Timestamp,
};
use sync_test_server::MemoryServer;
use sync_test_server::contract::ContractServer;

type PullAnswer<'a> =
    Box<dyn FnMut(&mut MemoryServer, SignedIn, &PullRequest) -> ServerAnswer<PullReply> + 'a>;

/// The in-memory server, but that each pull is answered by `pull`, which may ask the server or not.
pub struct PullsAnsweredBy<'a> {
    pub server: &'a mut MemoryServer,
    pub pull: PullAnswer<'a>,
}

impl SyncServer for PullsAnsweredBy<'_> {
    fn claim(&mut self, library: LibraryId, request: &ClaimRequest) -> ServerAnswer<LibraryReply> {
        self.server.claim(library, request)
    }

    fn admission_counter(&mut self, library: LibraryId) -> ServerAnswer<AdmissionCounterReply> {
        self.server.admission_counter(library)
    }

    fn admit(
        &mut self,
        library: LibraryId,
        request: &AdmissionRequest,
    ) -> ServerAnswer<AdmissionCounterReply> {
        self.server.admit(library, request)
    }

    fn challenge(
        &mut self,
        library: LibraryId,
        request: &ChallengeRequest,
    ) -> ServerAnswer<ChallengeReply> {
        self.server.challenge(library, request)
    }

    fn session(
        &mut self,
        library: LibraryId,
        request: &SessionRequest,
    ) -> ServerAnswer<SessionReply> {
        self.server.session(library, request)
    }

    fn prepare(&mut self, signed: SignedIn) -> ServerAnswer<PrepareReply> {
        self.server.prepare(signed)
    }

    fn pull(&mut self, signed: SignedIn, request: &PullRequest) -> ServerAnswer<PullReply> {
        (self.pull)(self.server, signed, request)
    }

    fn fetch_records(
        &mut self,
        signed: SignedIn,
        request: &FetchRequest,
    ) -> ServerAnswer<FetchReply> {
        self.server.fetch_records(signed, request)
    }

    fn push(&mut self, signed: SignedIn, request: &PushRequest) -> ServerAnswer<PushReply> {
        self.server.push(signed, request)
    }

    fn delete_library(&mut self, signed: SignedIn) -> ServerAnswer<OkReply> {
        self.server.delete_library(signed)
    }

    fn open_socket(&mut self, signed: SignedIn) -> ServerAnswer<SocketId> {
        self.server.open_socket(signed)
    }

    fn socket_events(&mut self, socket: SocketId, wait: Duration) -> Vec<SocketEvent> {
        self.server.socket_events(socket, wait)
    }
}

impl ContractServer for PullsAnsweredBy<'_> {
    fn set_clock(&mut self, now: Timestamp) {
        ContractServer::set_clock(self.server, now);
    }

    fn lose_next_reply(&mut self) {
        ContractServer::lose_next_reply(self.server);
    }

    fn set_used_bytes(&mut self, library: LibraryId, bytes: u64) {
        ContractServer::set_used_bytes(self.server, library, bytes);
    }
}
