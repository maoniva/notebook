use std::time::Duration;

use serde::Serialize;
use serde::de::DeserializeOwned;
use sync_protocol::{
    AdmissionCounterReply, AdmissionRequest, ChallengeReply, ChallengeRequest, ClaimRequest,
    ErrorReply, FetchReply, FetchRequest, LibraryAction, LibraryId, LibraryReply, OkReply,
    PrepareReply, PullReply, PullRequest, PushReply, PushRequest, Route, ServerAnswer,
    ServerFailure, SessionReply, SessionRequest, SessionToken, SignedIn, SocketEvent, SocketId,
    SyncServer, parse_json, to_json,
};
use ureq::Agent;
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};

use crate::server_address::SyncServerAddress;
use crate::server_socket::{PING_INTERVAL, ServerSocket, SocketStopper};
use crate::tls::crypto_provider;

/// What every request says it comes from. `workers.dev` refuses some libraries' own agents before the Worker runs.
pub const USER_AGENT: &str = concat!("NotebookRust/", env!("CARGO_PKG_VERSION"), " (sync)");

/// How long a connection to the server may take to open.
pub const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

/// How long a request may take, from connecting to the end of its reply.
pub const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);

/// The most bytes a reply's body may hold, past which it is not read.
pub const LARGEST_REPLY_BYTES: u64 = 16 * 1024 * 1024;

const REPLY_CHARACTERS_KEPT_IN_A_FAILURE: usize = 200;

/// The sync server over the network.
///
/// Each request goes over HTTPS through ureq, or HTTP for a local Worker, and the socket over a WebSocket through
/// tungstenite, both with TLS through rustls, ring and the platform's certificate check.
#[derive(Debug)]
pub struct NetworkServer {
    address: SyncServerAddress,
    agent: Agent,
    ping_interval: Duration,
    sockets: Vec<Option<ServerSocket>>,
}

impl NetworkServer {
    /// The server at `address`, whose sockets send the ping each time [`PING_INTERVAL`] passes with nothing sent.
    #[must_use]
    pub fn new(address: SyncServerAddress) -> Self {
        Self::with_ping_interval(address, PING_INTERVAL)
    }

    /// The server at `address`, whose sockets send the ping each time `ping_interval` passes with nothing sent.
    #[must_use]
    pub fn with_ping_interval(address: SyncServerAddress, ping_interval: Duration) -> Self {
        let tls = TlsConfig::builder()
            .provider(TlsProvider::Rustls)
            .root_certs(RootCerts::PlatformVerifier)
            .unversioned_rustls_crypto_provider(crypto_provider())
            .build();
        let agent: Agent = Agent::config_builder()
            .http_status_as_error(false)
            .timeout_connect(Some(CONNECT_TIMEOUT))
            .timeout_global(Some(REQUEST_TIMEOUT))
            .user_agent(USER_AGENT)
            .tls_config(tls)
            .build()
            .into();
        Self {
            address,
            agent,
            ping_interval,
            sockets: Vec::new(),
        }
    }

    /// The server's address.
    #[must_use]
    pub const fn address(&self) -> &SyncServerAddress {
        &self.address
    }

    /// What closes `socket` from this side, from any thread, so that a wait for its events ends at once with its
    /// [`SocketEvent::Closed`]; or `None` when it is not one of this server's open sockets.
    #[must_use]
    pub fn socket_stopper(&self, socket: SocketId) -> Option<SocketStopper> {
        self.socket(socket)?
            .as_ref()
            .and_then(ServerSocket::stopper)
    }

    fn socket(&self, socket: SocketId) -> Option<&Option<ServerSocket>> {
        usize::try_from(socket.0)
            .ok()
            .and_then(|index| self.sockets.get(index))
    }

    fn request<T: DeserializeOwned>(
        &self,
        (library, action): (LibraryId, LibraryAction),
        token: Option<SessionToken>,
        body: Option<String>,
    ) -> ServerAnswer<T> {
        let endpoint = Route::Library { library, action }.endpoint();
        let url = self.address.request_url(&endpoint.path);
        let authorization = token.map(|token| format!("Bearer {}", token.to_text()));
        let sent = match endpoint.method.as_str() {
            "POST" => {
                let request = self
                    .agent
                    .post(&url)
                    .header("Content-Type", "application/json");
                let request = match &authorization {
                    Some(authorization) => request.header("Authorization", authorization),
                    None => request,
                };
                request.send(body.unwrap_or_default())
            }
            method => {
                let request = if method == "DELETE" {
                    self.agent.delete(&url)
                } else {
                    self.agent.get(&url)
                };
                let request = match &authorization {
                    Some(authorization) => request.header("Authorization", authorization),
                    None => request,
                };
                request.call()
            }
        };
        let mut reply = sent.map_err(failure_of)?;
        let status = reply.status().as_u16();
        let body = reply
            .body_mut()
            .with_config()
            .limit(LARGEST_REPLY_BYTES)
            .read_to_vec()
            .map_err(failure_of)?;
        let body = String::from_utf8(body).map_err(|error| {
            ServerFailure::BrokeProtocol(format!("the reply is not UTF-8: {error}"))
        })?;
        answer(status, &body)
    }

    fn post<B: Serialize, T: DeserializeOwned>(
        &self,
        library: LibraryId,
        action: LibraryAction,
        body: &B,
    ) -> ServerAnswer<T> {
        self.request((library, action), None, Some(to_json(body)))
    }

    fn signed<B: Serialize, T: DeserializeOwned>(
        &self,
        signed: SignedIn,
        action: LibraryAction,
        body: Option<&B>,
    ) -> ServerAnswer<T> {
        self.request(
            (signed.library, action),
            Some(signed.token),
            body.map(to_json),
        )
    }
}

/// What a reply with `status` and `body` answers: its body when the status is 200, or the refusal it names when
/// that refusal's own status is the one that came.
pub fn answer<T: DeserializeOwned>(status: u16, body: &str) -> ServerAnswer<T> {
    if status == 200 {
        return parse_json(body).map_err(|error| ServerFailure::BrokeProtocol(error.to_string()));
    }
    let refusal: ErrorReply = parse_json(body).map_err(|error| {
        ServerFailure::BrokeProtocol(format!("status {status}: {error}: {}", start_of(body)))
    })?;
    if refusal.http_status() == status {
        Err(ServerFailure::Refused(refusal))
    } else {
        Err(ServerFailure::BrokeProtocol(format!(
            "{refusal:?} came with status {status}"
        )))
    }
}

/// Why a request that ureq could not finish has no reply to act on: a reply that came and breaks HTTP or the
/// length limit breaks the protocol, and any other failure means no reply came.
fn failure_of(error: ureq::Error) -> ServerFailure {
    match error {
        ureq::Error::BodyExceedsLimit(_) => ServerFailure::BrokeProtocol(format!(
            "the reply is longer than {LARGEST_REPLY_BYTES} bytes"
        )),
        ureq::Error::Protocol(_)
        | ureq::Error::Http(_)
        | ureq::Error::LargeResponseHeader(..)
        | ureq::Error::StatusCode(_) => ServerFailure::BrokeProtocol(error.to_string()),
        _ => ServerFailure::NoReply,
    }
}

fn start_of(body: &str) -> String {
    match body.char_indices().nth(REPLY_CHARACTERS_KEPT_IN_A_FAILURE) {
        Some((end, _)) => format!("{}…", &body[..end]),
        None => body.to_owned(),
    }
}

impl SyncServer for NetworkServer {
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
        let socket = ServerSocket::open(&self.address, signed, self.ping_interval)?;
        self.sockets.push(Some(socket));
        Ok(SocketId(self.sockets.len() as u64 - 1))
    }

    fn socket_events(&mut self, socket: SocketId, wait: Duration) -> Vec<SocketEvent> {
        let Some(slot) = usize::try_from(socket.0)
            .ok()
            .and_then(|index| self.sockets.get_mut(index))
        else {
            return Vec::new();
        };
        let Some(open) = slot.as_mut() else {
            return Vec::new();
        };
        let events = open.events(wait);
        if events
            .iter()
            .any(|event| matches!(event, SocketEvent::Closed { .. }))
        {
            *slot = None;
        }
        events
    }
}
