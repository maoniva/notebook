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
type PushAnswer<'a> =
    Box<dyn FnMut(&mut MemoryServer, SignedIn, &PushRequest) -> ServerAnswer<PushReply> + 'a>;
type ClaimAnswer<'a> =
    Box<dyn FnMut(&mut MemoryServer, LibraryId, &ClaimRequest) -> ServerAnswer<LibraryReply> + 'a>;
type AdmitAnswer<'a> = Box<
    dyn FnMut(
            &mut MemoryServer,
            LibraryId,
            &AdmissionRequest,
        ) -> ServerAnswer<AdmissionCounterReply>
        + 'a,
>;

/// The in-memory server, but that each pull, push, claim and admission is answered by a closure of its own, which may
/// ask the server or not.
pub struct AnsweredBy<'a> {
    server: &'a mut MemoryServer,
    pull: PullAnswer<'a>,
    push: PushAnswer<'a>,
    claim: ClaimAnswer<'a>,
    admit: AdmitAnswer<'a>,
}

impl<'a> AnsweredBy<'a> {
    /// The in-memory server answering everything itself.
    pub fn new(server: &'a mut MemoryServer) -> Self {
        Self {
            server,
            pull: Box::new(MemoryServer::pull),
            push: Box::new(MemoryServer::push),
            claim: Box::new(MemoryServer::claim),
            admit: Box::new(MemoryServer::admit),
        }
    }

    /// The same, but that `pull` answers each pull.
    pub fn pulls(
        self,
        pull: impl FnMut(&mut MemoryServer, SignedIn, &PullRequest) -> ServerAnswer<PullReply> + 'a,
    ) -> Self {
        Self {
            pull: Box::new(pull),
            ..self
        }
    }

    /// The same, but that `push` answers each push.
    pub fn pushes(
        self,
        push: impl FnMut(&mut MemoryServer, SignedIn, &PushRequest) -> ServerAnswer<PushReply> + 'a,
    ) -> Self {
        Self {
            push: Box::new(push),
            ..self
        }
    }
}

impl<'a> AnsweredBy<'a> {
    /// The same, but that `claim` answers each claim.
    pub fn claims(
        self,
        claim: impl FnMut(&mut MemoryServer, LibraryId, &ClaimRequest) -> ServerAnswer<LibraryReply>
        + 'a,
    ) -> Self {
        Self {
            claim: Box::new(claim),
            ..self
        }
    }

    /// The same, but that `admit` answers each admission.
    pub fn admits(
        self,
        admit: impl FnMut(
            &mut MemoryServer,
            LibraryId,
            &AdmissionRequest,
        ) -> ServerAnswer<AdmissionCounterReply>
        + 'a,
    ) -> Self {
        Self {
            admit: Box::new(admit),
            ..self
        }
    }
}

impl SyncServer for AnsweredBy<'_> {
    fn claim(&mut self, library: LibraryId, request: &ClaimRequest) -> ServerAnswer<LibraryReply> {
        (self.claim)(self.server, library, request)
    }

    fn admission_counter(&mut self, library: LibraryId) -> ServerAnswer<AdmissionCounterReply> {
        self.server.admission_counter(library)
    }

    fn admit(
        &mut self,
        library: LibraryId,
        request: &AdmissionRequest,
    ) -> ServerAnswer<AdmissionCounterReply> {
        (self.admit)(self.server, library, request)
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
        (self.push)(self.server, signed, request)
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

impl ContractServer for AnsweredBy<'_> {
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
