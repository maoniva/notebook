use std::time::Duration;

use sync_protocol::{
    AdmissionCounterReply, AdmissionRequest, ChallengeReply, ChallengeRequest, ClaimRequest,
    FetchReply, FetchRequest, LibraryId, LibraryReply, OkReply, PrepareReply, PullReply,
    PullRequest, PushReply, PushRequest, ServerAnswer, ServerFailure, SessionReply, SessionRequest,
    SignedIn, SocketEvent, SocketId, SyncServer, Timestamp,
};

use crate::contract::ContractServer;

/// A client of the Worker's test build (`services/sync/test/Worker/Entry.ts`), as a [`ContractServer`].
///
/// It holds a [`SyncServer`] that reaches the test build and the call of its test hooks by path, and loses a reply
/// on the test's side: the next request's answer, a reply read or a failure, is thrown away for `NoReply`.
pub struct WorkerTestBuild<S> {
    server: S,
    call_test_hook: Box<dyn FnMut(&str)>,
    lose_next_reply: bool,
}

impl<S: std::fmt::Debug> std::fmt::Debug for WorkerTestBuild<S> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WorkerTestBuild")
            .field("server", &self.server)
            .field("lose_next_reply", &self.lose_next_reply)
            .finish_non_exhaustive()
    }
}

impl<S: SyncServer> WorkerTestBuild<S> {
    /// The client of the test build that `server` reaches, whose hooks `call_test_hook` calls by their path and
    /// query, such as `/__test/clock/1800000000000`, panicking unless the hook answers.
    pub fn new(server: S, call_test_hook: impl FnMut(&str) + 'static) -> Self {
        Self {
            server,
            call_test_hook: Box::new(call_test_hook),
            lose_next_reply: false,
        }
    }

    fn answered<T>(&mut self, answer: ServerAnswer<T>) -> ServerAnswer<T> {
        if std::mem::take(&mut self.lose_next_reply) {
            return Err(ServerFailure::NoReply);
        }
        answer
    }
}

impl<S: SyncServer> SyncServer for WorkerTestBuild<S> {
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

impl<S: SyncServer> ContractServer for WorkerTestBuild<S> {
    fn set_clock(&mut self, now: Timestamp) {
        (self.call_test_hook)(&format!("/__test/clock/{}", now.get()));
    }

    fn lose_next_reply(&mut self) {
        self.lose_next_reply = true;
    }

    fn set_used_bytes(&mut self, library: LibraryId, bytes: u64) {
        (self.call_test_hook)(&format!(
            "/__test/used-bytes/{}?bytes={bytes}",
            library.to_text()
        ));
    }
}
