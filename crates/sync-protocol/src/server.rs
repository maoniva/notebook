use std::time::Duration;

use crate::account::{
    AdmissionCounterReply, AdmissionRequest, ChallengeReply, ChallengeRequest, ClaimRequest,
    LibraryReply, OkReply, PrepareReply, SessionReply, SessionRequest,
};
use crate::frames::ServerFrame;
use crate::identifiers::{LibraryId, SessionToken};
use crate::records::{FetchReply, FetchRequest, PullReply, PullRequest, PushReply, PushRequest};
use crate::refusals::ErrorReply;

/// Why a request to the server has no reply to act on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ServerFailure {
    /// The server answered with a refusal.
    Refused(ErrorReply),
    /// No reply came: the network is down, the reply was lost, or it took too long. The server may have done the
    /// work.
    NoReply,
    /// The reply broke the protocol, with what was wrong.
    BrokeProtocol(String),
}

/// A reply, or why there is none to act on.
pub type ServerAnswer<T> = Result<T, ServerFailure>;

/// A request to a library by a signed-in device: the library and the session's token.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SignedIn {
    /// The library.
    pub library: LibraryId,
    /// The session's token.
    pub token: SessionToken,
}

/// A socket the server opened, by a number its server gives.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SocketId(pub u64);

/// What a socket brings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SocketEvent {
    /// A frame from the server.
    Frame(ServerFrame),
    /// The server closed the socket with this code, or the connection was lost with none.
    Closed {
        /// The close code, if one came.
        code: Option<u16>,
    },
}

/// The sync server as a device sees it: each request of `docs/design/sync.md`, "Talking to the server", and its
/// reply. The network client and the in-memory server of the tests stand behind it.
pub trait SyncServer {
    /// `POST /lib/:id/claim`: start a library.
    ///
    /// # Errors
    ///
    /// The [`ServerFailure`] the request met.
    fn claim(&mut self, library: LibraryId, request: &ClaimRequest) -> ServerAnswer<LibraryReply>;

    /// `GET /lib/:id/recovery`: the admission counter.
    ///
    /// # Errors
    ///
    /// The [`ServerFailure`] the request met.
    fn admission_counter(&mut self, library: LibraryId) -> ServerAnswer<AdmissionCounterReply>;

    /// `POST /lib/:id/recover`: admit a device by proof.
    ///
    /// # Errors
    ///
    /// The [`ServerFailure`] the request met.
    fn admit(
        &mut self,
        library: LibraryId,
        request: &AdmissionRequest,
    ) -> ServerAnswer<AdmissionCounterReply>;

    /// `POST /lib/:id/auth/challenge`: a challenge to sign in with.
    ///
    /// # Errors
    ///
    /// The [`ServerFailure`] the request met.
    fn challenge(
        &mut self,
        library: LibraryId,
        request: &ChallengeRequest,
    ) -> ServerAnswer<ChallengeReply>;

    /// `POST /lib/:id/auth/session`: sign in with a signed challenge.
    ///
    /// # Errors
    ///
    /// The [`ServerFailure`] the request met.
    fn session(
        &mut self,
        library: LibraryId,
        request: &SessionRequest,
    ) -> ServerAnswer<SessionReply>;

    /// `GET /lib/:id/prepare`: the library, its generation and the device, before a round.
    ///
    /// # Errors
    ///
    /// The [`ServerFailure`] the request met.
    fn prepare(&mut self, signed: SignedIn) -> ServerAnswer<PrepareReply>;

    /// `POST /lib/:id/pull`: the next page of changes.
    ///
    /// # Errors
    ///
    /// The [`ServerFailure`] the request met.
    fn pull(&mut self, signed: SignedIn, request: &PullRequest) -> ServerAnswer<PullReply>;

    /// `POST /lib/:id/records`: records by name.
    ///
    /// # Errors
    ///
    /// The [`ServerFailure`] the request met.
    fn fetch_records(
        &mut self,
        signed: SignedIn,
        request: &FetchRequest,
    ) -> ServerAnswer<FetchReply>;

    /// `POST /lib/:id/push`: saves and deletions.
    ///
    /// # Errors
    ///
    /// The [`ServerFailure`] the request met.
    fn push(&mut self, signed: SignedIn, request: &PushRequest) -> ServerAnswer<PushReply>;

    /// `DELETE /lib/:id`: delete the library, whose id is refused for ever after.
    ///
    /// # Errors
    ///
    /// The [`ServerFailure`] the request met.
    fn delete_library(&mut self, signed: SignedIn) -> ServerAnswer<OkReply>;

    /// `GET /lib/:id/socket`, followed by the hello frame with the session's token.
    ///
    /// # Errors
    ///
    /// The [`ServerFailure`] the request met before the socket opened.
    fn open_socket(&mut self, signed: SignedIn) -> ServerAnswer<SocketId>;

    /// What the socket brought since it was last asked, oldest first, waiting up to `wait` for the first when
    /// nothing has come yet. A socket that is closed brings nothing more after its [`SocketEvent::Closed`].
    fn socket_events(&mut self, socket: SocketId, wait: Duration) -> Vec<SocketEvent>;
}
