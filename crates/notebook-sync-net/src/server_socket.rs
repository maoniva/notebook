use std::fmt;
use std::io::{self, ErrorKind, Read, Write};
use std::net::{Shutdown, TcpStream, ToSocketAddrs};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use rustls::pki_types::ServerName;
use rustls::{ClientConnection, StreamOwned};
use sync_protocol::{
    ClientFrame, LibraryAction, PING_FRAME, PONG_FRAME, Route, ServerFailure, ServerFrame,
    SignedIn, SocketEvent, parse_json, to_json,
};
use tungstenite::client::IntoClientRequest;
use tungstenite::handshake::HandshakeError;
use tungstenite::http::HeaderValue;
use tungstenite::{Message, WebSocket};

use crate::network_server::{
    CONNECT_TIMEOUT, LARGEST_REPLY_BYTES, REQUEST_TIMEOUT, USER_AGENT, answer,
};
use crate::server_address::SyncServerAddress;
use crate::tls::socket_tls_config;

/// How often a quiet socket sends the ping, which the Worker answers without waking, so that Cloudflare does not
/// close it.
pub const PING_INTERVAL: Duration = Duration::from_secs(30);

const SHORTEST_READ_WAIT: Duration = Duration::from_millis(1);

enum SocketStream {
    Plain(TcpStream),
    Secure(Box<StreamOwned<ClientConnection, TcpStream>>),
}

impl Read for SocketStream {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        match self {
            Self::Plain(stream) => stream.read(buf),
            Self::Secure(stream) => stream.read(buf),
        }
    }
}

impl Write for SocketStream {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        match self {
            Self::Plain(stream) => stream.write(buf),
            Self::Secure(stream) => stream.write(buf),
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        match self {
            Self::Plain(stream) => stream.flush(),
            Self::Secure(stream) => stream.flush(),
        }
    }
}

#[derive(Clone)]
struct SharedStream(Arc<Mutex<SocketStream>>);

impl SharedStream {
    fn lock(&self) -> MutexGuard<'_, SocketStream> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Read for SharedStream {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.lock().read(buf)
    }
}

impl Write for SharedStream {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.lock().write(buf)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.lock().flush()
    }
}

/// What closes a socket from this side, from another thread.
#[derive(Debug)]
pub struct SocketStopper(TcpStream);

impl SocketStopper {
    /// Shuts the socket's connection down, which ends a wait for its events with its close.
    pub fn stop(&self) {
        let _already_closed = self.0.shutdown(Shutdown::Both);
    }
}

/// An open WebSocket to the server: its connection, how often it pings, and when the device last sent anything on
/// it.
pub struct ServerSocket {
    websocket: WebSocket<SharedStream>,
    connection: TcpStream,
    ping_interval: Duration,
    last_sent: Instant,
    closed: bool,
}

impl fmt::Debug for ServerSocket {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ServerSocket")
            .field("closed", &self.closed)
            .finish_non_exhaustive()
    }
}

fn no_reply(_lost: impl std::error::Error) -> ServerFailure {
    ServerFailure::NoReply
}

fn connect(address: &SyncServerAddress) -> Result<TcpStream, ServerFailure> {
    let places = (address.host(), address.port())
        .to_socket_addrs()
        .map_err(no_reply)?;
    let mut last_failure = ServerFailure::NoReply;
    for place in places {
        match TcpStream::connect_timeout(&place, CONNECT_TIMEOUT) {
            Ok(stream) => {
                stream
                    .set_read_timeout(Some(REQUEST_TIMEOUT))
                    .and_then(|()| stream.set_write_timeout(Some(REQUEST_TIMEOUT)))
                    .and_then(|()| stream.set_nodelay(true))
                    .map_err(no_reply)?;
                return Ok(stream);
            }
            Err(error) => last_failure = no_reply(error),
        }
    }
    Err(last_failure)
}

fn secured(address: &SyncServerAddress, stream: TcpStream) -> Result<SocketStream, ServerFailure> {
    if !address.is_secure() {
        return Ok(SocketStream::Plain(stream));
    }
    let config = socket_tls_config()
        .map_err(|error| ServerFailure::BrokeProtocol(format!("TLS cannot start: {error}")))?;
    let name = ServerName::try_from(address.host().to_owned())
        .map_err(|error| ServerFailure::BrokeProtocol(format!("no TLS name: {error}")))?;
    let connection = ClientConnection::new(config, name)
        .map_err(|error| ServerFailure::BrokeProtocol(format!("TLS cannot start: {error}")))?;
    Ok(SocketStream::Secure(Box::new(StreamOwned::new(
        connection, stream,
    ))))
}

fn refused_upgrade(
    failure: HandshakeError<tungstenite::ClientHandshake<SharedStream>>,
    stream: &SharedStream,
) -> ServerFailure {
    match failure {
        HandshakeError::Failure(tungstenite::Error::Http(response)) => {
            let status = response.status().as_u16();
            let length = response
                .headers()
                .get("content-length")
                .and_then(|length| length.to_str().ok())
                .and_then(|length| length.trim().parse::<u64>().ok())
                .unwrap_or(0);
            if length > LARGEST_REPLY_BYTES {
                return ServerFailure::BrokeProtocol(format!(
                    "the refused socket's reply claims {length} bytes, more than {LARGEST_REPLY_BYTES}"
                ));
            }
            let length = usize::try_from(length).unwrap_or(usize::MAX);
            let mut body = response.body().clone().unwrap_or_default();
            if body.len() < length {
                let mut rest = vec![0; length - body.len()];
                if stream.clone().read_exact(&mut rest).is_err() {
                    return ServerFailure::NoReply;
                }
                body.extend(rest);
            }
            match answer::<()>(status, &String::from_utf8_lossy(&body)) {
                Err(refused) => refused,
                Ok(()) => ServerFailure::BrokeProtocol(format!(
                    "the socket was not upgraded, with status {status}"
                )),
            }
        }
        HandshakeError::Failure(tungstenite::Error::Io(_)) | HandshakeError::Interrupted(_) => {
            ServerFailure::NoReply
        }
        HandshakeError::Failure(other) => ServerFailure::BrokeProtocol(other.to_string()),
    }
}

impl ServerSocket {
    /// Opens the socket of `signed`'s library at `address` and sends the hello frame with the session's token. The
    /// socket sends the ping each time `ping_interval` passes with nothing sent.
    ///
    /// # Errors
    ///
    /// [`ServerFailure::NoReply`] when the server cannot be reached, or the refusal it upgraded the socket with.
    pub fn open(
        address: &SyncServerAddress,
        signed: SignedIn,
        ping_interval: Duration,
    ) -> Result<Self, ServerFailure> {
        let path = Route::Library {
            library: signed.library,
            action: LibraryAction::Socket,
        }
        .endpoint()
        .path;
        let mut request = address
            .socket_url(&path)
            .into_client_request()
            .map_err(|error| ServerFailure::BrokeProtocol(error.to_string()))?;
        request
            .headers_mut()
            .insert("User-Agent", HeaderValue::from_static(USER_AGENT));
        let connection = connect(address)?;
        let stream = SharedStream(Arc::new(Mutex::new(secured(
            address,
            connection.try_clone().map_err(no_reply)?,
        )?)));
        let (mut websocket, _upgraded) = tungstenite::client(request, stream.clone())
            .map_err(|failure| refused_upgrade(failure, &stream))?;
        let hello = to_json(&ClientFrame::Hello {
            token: signed.token,
        });
        websocket.send(Message::text(hello)).map_err(no_reply)?;
        Ok(Self {
            websocket,
            connection,
            ping_interval,
            last_sent: Instant::now(),
            closed: false,
        })
    }

    /// What closes this socket from another thread, or `None` when its connection cannot be shared.
    #[must_use]
    pub fn stopper(&self) -> Option<SocketStopper> {
        self.connection.try_clone().ok().map(SocketStopper)
    }

    /// The next thing the socket brings, waiting up to `wait` for it, and sending the ping each time its ping
    /// interval passes with nothing sent. A socket that is closed brings nothing after its
    /// [`SocketEvent::Closed`].
    pub fn events(&mut self, wait: Duration) -> Vec<SocketEvent> {
        if self.closed {
            return Vec::new();
        }
        let until = Instant::now() + wait;
        loop {
            let now = Instant::now();
            if self.last_sent + self.ping_interval <= now {
                if self.websocket.send(Message::text(PING_FRAME)).is_err() {
                    return self.closed_with(None);
                }
                self.last_sent = now;
            }
            if until <= now {
                return Vec::new();
            }
            let read_wait = until
                .min(self.last_sent + self.ping_interval)
                .saturating_duration_since(now)
                .max(SHORTEST_READ_WAIT);
            if self.connection.set_read_timeout(Some(read_wait)).is_err() {
                return self.closed_with(None);
            }
            match self.websocket.read() {
                Ok(Message::Text(text)) if text.as_str() == PONG_FRAME => {}
                Ok(Message::Text(text)) => {
                    return match parse_json::<ServerFrame>(text.as_str()) {
                        Ok(frame) => vec![SocketEvent::Frame(frame)],
                        Err(_unknown_frame) => Vec::new(),
                    };
                }
                Ok(Message::Close(frame)) => {
                    return self.closed_with(frame.map(|frame| frame.code.into()));
                }
                Ok(_) => {}
                Err(tungstenite::Error::Io(error))
                    if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
                Err(_) => return self.closed_with(None),
            }
        }
    }

    fn closed_with(&mut self, code: Option<u16>) -> Vec<SocketEvent> {
        self.closed = true;
        let _already_closed = self.connection.shutdown(Shutdown::Both);
        vec![SocketEvent::Closed { code }]
    }
}
