use std::io::{self, BufRead, BufReader, ErrorKind, Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::Serialize;
use serde::de::DeserializeOwned;
use sync_protocol::{
    ClientFrame, ErrorReply, LibraryAction, LibraryId, PING_FRAME, PONG_FRAME, Route, ServerAnswer,
    ServerFailure, ServerFrame, SessionToken, SignedIn, SocketEvent, SocketId, SyncServer,
    Timestamp, parse_json, to_json,
};
use sync_test_server::MemoryServer;
use tungstenite::protocol::CloseFrame;
use tungstenite::{Message, WebSocket};

use crate::devices::PATIENCE;

const POLL: Duration = Duration::from_millis(5);

/// A sync server on a local port that a test scripts: the in-memory server's rules behind HTTP and a WebSocket,
/// a log of what the device asked, and knobs that refuse, hold or drop what it asks.
pub struct ScriptedServer {
    port: u16,
    shared: Arc<Shared>,
}

/// What a device asked of the server.
#[derive(Debug, Default)]
pub struct ServerLog {
    /// Each request's action by its path after `/lib/:id/`, such as `pull` or `socket`, oldest first.
    pub requests: Vec<String>,
    /// The token of each socket's hello, oldest first.
    pub hellos: Vec<SessionToken>,
    /// The tokens of the sessions the server gave, oldest first.
    pub sessions: Vec<SessionToken>,
    /// Each text frame the device sent on a socket, oldest first.
    pub socket_frames: Vec<String>,
    /// How many sockets that opened have ended, by either side.
    pub sockets_ended: usize,
}

#[derive(Default)]
struct Knobs {
    refused: Vec<(LibraryAction, ErrorReply)>,
    refused_once: Vec<(LibraryAction, ErrorReply)>,
    held: Vec<LibraryAction>,
    sockets_dropped_before_ready: bool,
}

struct OpenSocket {
    number: u64,
    token: SessionToken,
    commands: Sender<SocketCommand>,
}

enum SocketCommand {
    Send(ServerFrame),
    Drop,
}

struct Shared {
    memory: Mutex<MemoryServer>,
    log: Mutex<ServerLog>,
    knobs: Mutex<Knobs>,
    sockets: Mutex<Vec<OpenSocket>>,
    next_socket_number: AtomicU64,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn now_on_the_server() -> Timestamp {
    let since_epoch = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("the clock is past 1970");
    Timestamp::new(u64::try_from(since_epoch.as_millis()).expect("a time in range"))
        .expect("a timestamp")
}

impl ScriptedServer {
    /// A server with no library, its clock at the system's time, answering every request.
    pub fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
        let port = listener.local_addr().expect("its address").port();
        let shared = Arc::new(Shared {
            memory: Mutex::new(MemoryServer::new(now_on_the_server(), 7)),
            log: Mutex::default(),
            knobs: Mutex::default(),
            sockets: Mutex::default(),
            next_socket_number: AtomicU64::new(0),
        });
        let serving = Arc::clone(&shared);
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let shared = Arc::clone(&serving);
                thread::spawn(move || serve_connection(&shared, stream));
            }
        });
        Self { port, shared }
    }

    /// The address a device reaches the server at.
    pub fn address(&self) -> String {
        format!("http://127.0.0.1:{}", self.port)
    }

    /// Sets the server's clock to `ahead` past the system's time, as the time it decides sessions by.
    pub fn set_clock_ahead(&self, ahead: Duration) {
        let ahead = u64::try_from(ahead.as_millis()).expect("a time in range");
        let now = Timestamp::new(now_on_the_server().get() + ahead).expect("a timestamp");
        lock(&self.shared.memory).set_clock(now);
    }

    /// What the device asked so far.
    pub fn log(&self) -> MutexGuard<'_, ServerLog> {
        lock(&self.shared.log)
    }

    /// How many requests of the action at `path` came.
    pub fn requests_of(&self, path: &str) -> usize {
        self.log()
            .requests
            .iter()
            .filter(|request| *request == path)
            .count()
    }

    /// How many sockets are open.
    pub fn open_sockets(&self) -> usize {
        lock(&self.shared.sockets).len()
    }

    /// Which of the sessions the server gave each open socket belongs to, by its place among them from 0, oldest
    /// socket first.
    pub fn open_socket_sessions(&self) -> Vec<Option<usize>> {
        let tokens: Vec<SessionToken> = lock(&self.shared.sockets)
            .iter()
            .map(|socket| socket.token)
            .collect();
        self.log().session_numbers(&tokens)
    }

    /// Which of the sessions the server gave each socket's hello carried, by its place among them from 0, oldest
    /// hello first.
    pub fn hello_sessions(&self) -> Vec<Option<usize>> {
        let log = self.log();
        log.session_numbers(&log.hellos)
    }

    /// Refuses every request of `action` with `refusal`, until [`Self::stop_refusing`].
    pub fn refuse(&self, action: LibraryAction, refusal: ErrorReply) {
        lock(&self.shared.knobs).refused.push((action, refusal));
    }

    /// Refuses the next request of `action` with `refusal`.
    pub fn refuse_once(&self, action: LibraryAction, refusal: ErrorReply) {
        lock(&self.shared.knobs)
            .refused_once
            .push((action, refusal));
    }

    /// Answers every request again.
    pub fn stop_refusing(&self) {
        lock(&self.shared.knobs).refused.clear();
    }

    /// Holds every request of `action`, the socket's upgrade among them, unanswered until [`Self::release`].
    pub fn hold(&self, action: LibraryAction) {
        lock(&self.shared.knobs).held.push(action);
    }

    /// Answers the requests held.
    pub fn release(&self) {
        lock(&self.shared.knobs).held.clear();
    }

    /// Drops each socket's connection after its hello, before `ready`, while `dropped` holds.
    pub fn drop_sockets_before_ready(&self, dropped: bool) {
        lock(&self.shared.knobs).sockets_dropped_before_ready = dropped;
    }

    /// Drops every open socket's connection, with no close frame.
    pub fn drop_sockets(&self) {
        for socket in lock(&self.shared.sockets).iter() {
            let _ended = socket.commands.send(SocketCommand::Drop);
        }
    }

    /// Sends `frame` on every open socket.
    pub fn send_frame(&self, frame: ServerFrame) {
        for socket in lock(&self.shared.sockets).iter() {
            let _ended = socket.commands.send(SocketCommand::Send(frame));
        }
    }

    /// Waits until `reached` holds of the server, or fails after [`PATIENCE`] saying what it waited for.
    pub fn wait_until(&self, waited_for: &str, reached: impl Fn(&Self) -> bool) {
        let until = Instant::now() + PATIENCE;
        while !reached(self) {
            assert!(
                Instant::now() < until,
                "the server never saw {waited_for}; it saw {:?}",
                self.log().requests
            );
            thread::sleep(POLL);
        }
    }
}

fn wait_while_held(shared: &Shared, action: LibraryAction) {
    while lock(&shared.knobs).held.contains(&action) {
        thread::sleep(POLL);
    }
}

struct RequestHead {
    raw: Vec<u8>,
    method: String,
    path: String,
    content_length: usize,
    token: Option<SessionToken>,
}

fn read_head(reader: &mut BufReader<TcpStream>) -> Option<RequestHead> {
    let mut raw = Vec::new();
    let mut lines = Vec::new();
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).ok()? == 0 {
            return None;
        }
        raw.extend(line.as_bytes());
        let line = line.trim_end().to_owned();
        if line.is_empty() {
            break;
        }
        lines.push(line);
    }
    let mut request_line = lines.first()?.split(' ');
    let method = request_line.next()?.to_owned();
    let path = request_line.next()?.to_owned();
    let header = |name: &str| {
        lines.iter().skip(1).find_map(|line| {
            let (found, value) = line.split_once(':')?;
            found
                .eq_ignore_ascii_case(name)
                .then(|| value.trim().to_owned())
        })
    };
    Some(RequestHead {
        raw,
        content_length: header("content-length")
            .and_then(|length| length.parse().ok())
            .unwrap_or(0),
        token: header("authorization")
            .and_then(|value| SessionToken::parse(value.strip_prefix("Bearer ")?)),
        method,
        path,
    })
}

fn serve_connection(shared: &Arc<Shared>, stream: TcpStream) {
    let Ok(reading) = stream.try_clone() else {
        return;
    };
    let mut reader = BufReader::new(reading);
    let mut writer = stream;
    while let Some(head) = read_head(&mut reader) {
        let Some(Route::Library { library, action }) = Route::parse(&head.method, &head.path)
        else {
            return;
        };
        lock(&shared.log)
            .requests
            .push(action.method_and_path().1.to_owned());
        wait_while_held(shared, action);
        if action == LibraryAction::Socket {
            let stream = ConnectionReadFromItsHeadAgain {
                reading: io::Cursor::new(head.raw).chain(reader),
                writer,
            };
            serve_socket(shared, library, stream);
            return;
        }
        let mut body = vec![0; head.content_length];
        if reader.read_exact(&mut body).is_err() {
            return;
        }
        let request = LibraryRequest {
            library,
            action,
            token: head.token,
            body: String::from_utf8(body).unwrap_or_default(),
        };
        let Some((status, reply)) = answer(shared, &request) else {
            let _gone = writer.shutdown(Shutdown::Both);
            return;
        };
        let response = format!(
            "HTTP/1.1 {status} Answered\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{reply}",
            reply.len()
        );
        if writer.write_all(response.as_bytes()).is_err() {
            return;
        }
    }
}

fn reply_of<T: Serialize>(answer: ServerAnswer<T>) -> Option<(u16, String)> {
    match answer {
        Ok(reply) => Some((200, to_json(&reply))),
        Err(ServerFailure::Refused(refusal)) => Some((refusal.http_status(), to_json(&refusal))),
        Err(ServerFailure::NoReply | ServerFailure::BrokeProtocol(_)) => None,
    }
}

fn as_signed<T>(
    signed: Option<SignedIn>,
    ask: impl FnOnce(SignedIn) -> ServerAnswer<T>,
) -> ServerAnswer<T> {
    signed.map_or(Err(ServerFailure::Refused(ErrorReply::Unauthorized)), ask)
}

fn body_of<T: DeserializeOwned>(body: &str) -> Option<T> {
    parse_json(body).ok()
}

struct LibraryRequest {
    library: LibraryId,
    action: LibraryAction,
    token: Option<SessionToken>,
    body: String,
}

impl ServerLog {
    fn session_numbers(&self, tokens: &[SessionToken]) -> Vec<Option<usize>> {
        tokens
            .iter()
            .map(|token| self.sessions.iter().position(|session| session == token))
            .collect()
    }
}

impl Knobs {
    fn refusal_of(&mut self, action: LibraryAction) -> Option<ErrorReply> {
        if let Some(place) = self
            .refused_once
            .iter()
            .position(|(refused, _)| *refused == action)
        {
            return Some(self.refused_once.remove(place).1);
        }
        self.refused
            .iter()
            .find(|(refused, _)| *refused == action)
            .map(|(_, refusal)| refusal.clone())
    }
}

fn answer(shared: &Shared, request: &LibraryRequest) -> Option<(u16, String)> {
    let refusal = lock(&shared.knobs).refusal_of(request.action);
    if let Some(refusal) = refusal {
        return reply_of::<()>(Err(ServerFailure::Refused(refusal)));
    }
    let (reply, session) = answer_from_memory(&mut lock(&shared.memory), request);
    if let Some(session) = session {
        lock(&shared.log).sessions.push(session);
    }
    reply
}

fn answer_from_memory(
    memory: &mut MemoryServer,
    request: &LibraryRequest,
) -> (Option<(u16, String)>, Option<SessionToken>) {
    let library = request.library;
    let body = request.body.as_str();
    let signed = request.token.map(|token| SignedIn { library, token });
    let reply = match request.action {
        LibraryAction::Claim => {
            body_of(body).and_then(|asked| reply_of(memory.claim(library, &asked)))
        }
        LibraryAction::RecoveryCounter => reply_of(memory.admission_counter(library)),
        LibraryAction::Recover => {
            body_of(body).and_then(|asked| reply_of(memory.admit(library, &asked)))
        }
        LibraryAction::Challenge => {
            body_of(body).and_then(|asked| reply_of(memory.challenge(library, &asked)))
        }
        LibraryAction::Session => {
            let Some(asked) = body_of(body) else {
                return (None, None);
            };
            let answer = memory.session(library, &asked);
            let session = answer.as_ref().ok().map(|session| session.token);
            return (reply_of(answer), session);
        }
        LibraryAction::Prepare => reply_of(as_signed(signed, |signed| memory.prepare(signed))),
        LibraryAction::Pull => body_of(body)
            .and_then(|asked| reply_of(as_signed(signed, |signed| memory.pull(signed, &asked)))),
        LibraryAction::FetchRecords => body_of(body).and_then(|asked| {
            reply_of(as_signed(signed, |signed| {
                memory.fetch_records(signed, &asked)
            }))
        }),
        LibraryAction::Push => body_of(body)
            .and_then(|asked| reply_of(as_signed(signed, |signed| memory.push(signed, &asked)))),
        LibraryAction::Delete => {
            reply_of(as_signed(signed, |signed| memory.delete_library(signed)))
        }
        LibraryAction::Socket => None,
    };
    (reply, None)
}

struct ConnectionReadFromItsHeadAgain {
    reading: io::Chain<io::Cursor<Vec<u8>>, BufReader<TcpStream>>,
    writer: TcpStream,
}

impl Read for ConnectionReadFromItsHeadAgain {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.reading.read(buf)
    }
}

impl Write for ConnectionReadFromItsHeadAgain {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.writer.write(buf)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.writer.flush()
    }
}

fn serve_socket(shared: &Arc<Shared>, library: LibraryId, stream: ConnectionReadFromItsHeadAgain) {
    let Ok(connection) = stream.writer.try_clone() else {
        return;
    };
    let Ok(mut websocket) = tungstenite::accept(stream) else {
        return;
    };
    let Ok(Message::Text(hello)) = websocket.read() else {
        return;
    };
    let Ok(ClientFrame::Hello { token }) = parse_json(hello.as_str()) else {
        return;
    };
    lock(&shared.log).hellos.push(token);
    if lock(&shared.knobs).sockets_dropped_before_ready {
        let _gone = connection.shutdown(Shutdown::Both);
        return;
    }
    let Ok(socket) = lock(&shared.memory).open_socket(SignedIn { library, token }) else {
        let _gone = connection.shutdown(Shutdown::Both);
        return;
    };
    let (commands, commanded) = mpsc::channel();
    let number = shared.next_socket_number.fetch_add(1, Ordering::Relaxed);
    lock(&shared.sockets).push(OpenSocket {
        number,
        token,
        commands,
    });
    let _read_timeout_set = connection.set_read_timeout(Some(POLL));
    let sides = SocketSides {
        connection,
        memory_socket: socket,
        commanded,
    };
    keep_socket(shared, &mut websocket, &sides);
    let _gone = sides.connection.shutdown(Shutdown::Both);
    lock(&shared.sockets).retain(|open| open.number != number);
    lock(&shared.log).sockets_ended += 1;
}

struct SocketSides {
    connection: TcpStream,
    memory_socket: SocketId,
    commanded: Receiver<SocketCommand>,
}

fn keep_socket(
    shared: &Shared,
    websocket: &mut WebSocket<ConnectionReadFromItsHeadAgain>,
    sides: &SocketSides,
) {
    loop {
        match websocket.read() {
            Ok(Message::Text(text)) => {
                lock(&shared.log)
                    .socket_frames
                    .push(text.as_str().to_owned());
                if text.as_str() == PING_FRAME && websocket.send(Message::text(PONG_FRAME)).is_err()
                {
                    return;
                }
            }
            Ok(Message::Close(_)) => return,
            Ok(_) => {}
            Err(tungstenite::Error::Io(error))
                if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
            Err(_) => return,
        }
        let events = lock(&shared.memory).socket_events(sides.memory_socket, Duration::ZERO);
        for event in events {
            match event {
                SocketEvent::Frame(frame) => {
                    if websocket.send(Message::text(to_json(&frame))).is_err() {
                        return;
                    }
                }
                SocketEvent::Closed { code } => {
                    let frame = code.map(|code| CloseFrame {
                        code: code.into(),
                        reason: "".into(),
                    });
                    let _closing = websocket.close(frame);
                    let _sent = websocket.flush();
                    return;
                }
            }
        }
        while let Ok(command) = sides.commanded.try_recv() {
            match command {
                SocketCommand::Send(frame) => {
                    if websocket.send(Message::text(to_json(&frame))).is_err() {
                        return;
                    }
                }
                SocketCommand::Drop => {
                    let _gone = sides.connection.shutdown(Shutdown::Both);
                    return;
                }
            }
        }
    }
}
