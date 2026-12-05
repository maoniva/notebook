mod access;
mod entropy;
mod records;
mod settings;

use std::collections::{HashMap, VecDeque};
use std::time::Duration;

use sync_protocol::{
    AdmissionCounterReply, AdmissionRequest, ChallengeReply, ChallengeRequest, ClaimRequest,
    Cursor, DeviceId, ErrorReply, FetchReply, FetchRequest, Generation, LIBRARY_DELETED_CLOSE_CODE,
    LibraryId, LibraryReply, OkReply, PrepareReply, PullReply, PullRequest, PushReply, PushRequest,
    ServerAnswer, ServerFailure, ServerFrame, SessionReply, SessionRequest, SignedIn, SocketEvent,
    SocketId, SyncServer, Timestamp, UNAUTHORIZED_CLOSE_CODE, Yes,
};

use self::access::{Access, registration_refusal};
use self::entropy::Entropy;
use self::records::Records;
pub use self::settings::ServerSettings;

#[derive(Debug)]
struct ActiveLibrary {
    access: Access,
    records: Records,
}

#[derive(Debug)]
enum LibraryState {
    Active(Box<ActiveLibrary>),
    Deleted,
}

#[derive(Debug)]
struct MemorySocket {
    library: LibraryId,
    device: Option<DeviceId>,
    session_expires_at: Timestamp,
    events: VecDeque<SocketEvent>,
    open: bool,
}

impl MemorySocket {
    fn refuse(&mut self, frame: ServerFrame, code: u16) {
        self.events.push_back(SocketEvent::Frame(frame));
        self.events
            .push_back(SocketEvent::Closed { code: Some(code) });
        self.device = None;
        self.open = false;
    }

    const fn is_open(&self) -> bool {
        self.open
    }
}

/// The sync server in memory, with the Worker's rules and knobs a test turns.
///
/// It keeps the Worker's rules on records, versions, tombstones, pages, cursors, quota, throttling, admission and
/// sessions. Its clock stays where a test sets it, and the nonces and tokens it makes come from a seeded source.
#[derive(Debug)]
pub struct MemoryServer {
    now: Timestamp,
    settings: ServerSettings,
    libraries: HashMap<LibraryId, LibraryState>,
    sockets: Vec<MemorySocket>,
    entropy: Entropy,
    lose_next_reply: bool,
    lose_next_pull_reply: bool,
}

impl MemoryServer {
    /// A server with no library, the deployed settings and its clock at `now`, making its nonces and tokens from
    /// `seed`.
    #[must_use]
    pub fn new(now: Timestamp, seed: u64) -> Self {
        Self {
            now,
            settings: ServerSettings::DEPLOYED,
            libraries: HashMap::new(),
            sockets: Vec::new(),
            entropy: Entropy::seeded(seed),
            lose_next_reply: false,
            lose_next_pull_reply: false,
        }
    }

    /// Sets the server's clock, which stays at this time until it is set again.
    pub const fn set_clock(&mut self, now: Timestamp) {
        self.now = now;
    }

    /// Changes the limits the server keeps.
    pub const fn set_settings(&mut self, settings: ServerSettings) {
        self.settings = settings;
    }

    /// Loses the reply to the next request, after the server has done its work.
    pub const fn lose_next_reply(&mut self) {
        self.lose_next_reply = true;
    }

    /// Loses the reply to the next pull, after the server has done its work, whatever requests come before it.
    pub const fn lose_next_pull_reply(&mut self) {
        self.lose_next_pull_reply = true;
    }

    /// Deletes `library` as the owner emptying the server by hand would: every route then answers `notFound`, and
    /// its sockets close with `libraryDeleted`.
    pub fn delete_library_by_hand(&mut self, library: LibraryId) {
        if !matches!(self.libraries.get(&library), Some(LibraryState::Active(_))) {
            return;
        }
        self.libraries.insert(library, LibraryState::Deleted);
        for socket in self.library_sockets(library) {
            socket.refuse(ServerFrame::LibraryDeleted, LIBRARY_DELETED_CLOSE_CODE);
        }
    }

    /// Moves `library` to its next generation, keeping its records, as the owner resetting it by hand would: every
    /// cursor and push of the generation before is then refused with `generationMismatch`.
    pub fn start_next_generation_by_hand(&mut self, library: LibraryId) {
        if let Some(LibraryState::Active(active)) = self.libraries.get_mut(&library) {
            active.records.start_next_generation();
        }
    }

    /// Every library the server holds and has not deleted, smallest id first.
    #[must_use]
    pub fn active_libraries(&self) -> Vec<LibraryId> {
        let mut libraries: Vec<LibraryId> = self
            .libraries
            .iter()
            .filter(|(_, state)| matches!(state, LibraryState::Active(_)))
            .map(|(library, _)| *library)
            .collect();
        libraries.sort();
        libraries
    }

    /// Counts the library as holding this many bytes of payloads, as the Worker's test build does.
    pub fn set_used_bytes(&mut self, library: LibraryId, bytes: u64) {
        if let Some(LibraryState::Active(active)) = self.libraries.get_mut(&library) {
            active.records.set_used_bytes(bytes);
        }
    }

    fn answer<T>(&mut self, outcome: Result<T, ErrorReply>) -> ServerAnswer<T> {
        if std::mem::take(&mut self.lose_next_reply) {
            return Err(ServerFailure::NoReply);
        }
        outcome.map_err(ServerFailure::Refused)
    }

    fn active(&mut self, library: LibraryId) -> Result<&mut ActiveLibrary, ErrorReply> {
        match self.libraries.get_mut(&library) {
            Some(LibraryState::Active(active)) => Ok(active),
            _ => Err(ErrorReply::NotFound),
        }
    }

    fn signed(&mut self, signed: SignedIn) -> Result<(&mut ActiveLibrary, DeviceId), ErrorReply> {
        let now = self.now;
        let settings = self.settings;
        let active = self.active(signed.library)?;
        let session = active
            .access
            .session_for(signed.token, now)
            .ok_or(ErrorReply::Unauthorized)?;
        if let Some(refusal) = active.access.throttled(session.device, now, &settings) {
            return Err(refusal);
        }
        Ok((active, session.device))
    }

    fn library_sockets(&mut self, library: LibraryId) -> impl Iterator<Item = &mut MemorySocket> {
        self.sockets
            .iter_mut()
            .filter(move |socket| socket.library == library && socket.is_open())
    }

    fn broadcast_changes(&mut self, library: LibraryId, writer: DeviceId, cursor: Cursor) {
        let now = self.now;
        for socket in self.library_sockets(library) {
            match socket.device {
                Some(_) if socket.session_expires_at.has_passed(now) => {
                    socket.refuse(ServerFrame::Unauthorized, UNAUTHORIZED_CLOSE_CODE);
                }
                Some(device) if device != writer => socket
                    .events
                    .push_back(SocketEvent::Frame(ServerFrame::ChangesAvailable { cursor })),
                _ => {}
            }
        }
    }

    fn claimed(
        &mut self,
        library: LibraryId,
        request: &ClaimRequest,
    ) -> Result<LibraryReply, ErrorReply> {
        if let Some(refusal) = registration_refusal(&request.device) {
            return Err(refusal);
        }
        let reply = LibraryReply {
            library,
            generation: Generation::SMALLEST,
        };
        match self.libraries.get(&library) {
            Some(LibraryState::Deleted) => Err(ErrorReply::NotFound),
            Some(LibraryState::Active(active)) if active.access.knows(request.device.device_id) => {
                Ok(LibraryReply {
                    generation: active.records.generation(),
                    ..reply
                })
            }
            Some(LibraryState::Active(_)) => Err(ErrorReply::LibraryExists),
            None => {
                let active = ActiveLibrary {
                    access: Access::founded(library, &request.device, request.verifier),
                    records: Records::new(),
                };
                self.libraries
                    .insert(library, LibraryState::Active(Box::new(active)));
                Ok(reply)
            }
        }
    }

    fn pushed(&mut self, signed: SignedIn, request: &PushRequest) -> Result<PushReply, ErrorReply> {
        let now = self.now;
        let settings = self.settings;
        let (active, device) = self.signed(signed)?;
        let (reply, cursor) = active.records.push(request, now, &settings)?;
        if let Some(cursor) = cursor {
            self.broadcast_changes(signed.library, device, cursor);
        }
        Ok(reply)
    }

    fn deleted(&mut self, signed: SignedIn) -> Result<OkReply, ErrorReply> {
        self.signed(signed)?;
        self.libraries.insert(signed.library, LibraryState::Deleted);
        for socket in self.library_sockets(signed.library) {
            socket.refuse(ServerFrame::LibraryDeleted, LIBRARY_DELETED_CLOSE_CODE);
        }
        Ok(OkReply { ok: Yes })
    }

    fn opened_socket(&mut self, signed: SignedIn) -> Result<SocketId, ErrorReply> {
        let now = self.now;
        let session = self
            .active(signed.library)?
            .access
            .session_for(signed.token, now);
        let mut socket = MemorySocket {
            library: signed.library,
            device: None,
            session_expires_at: now,
            events: VecDeque::new(),
            open: true,
        };
        match session {
            Some(session) => {
                socket.device = Some(session.device);
                socket.session_expires_at = session.expires_at;
                socket
                    .events
                    .push_back(SocketEvent::Frame(ServerFrame::Ready {
                        device_id: session.device,
                    }));
            }
            None => socket.refuse(ServerFrame::Unauthorized, UNAUTHORIZED_CLOSE_CODE),
        }
        self.sockets.push(socket);
        Ok(SocketId(self.sockets.len() as u64 - 1))
    }
}

impl SyncServer for MemoryServer {
    fn claim(&mut self, library: LibraryId, request: &ClaimRequest) -> ServerAnswer<LibraryReply> {
        let outcome = self.claimed(library, request);
        self.answer(outcome)
    }

    fn admission_counter(&mut self, library: LibraryId) -> ServerAnswer<AdmissionCounterReply> {
        let outcome = self
            .active(library)
            .map(|active| active.access.admission_counter());
        self.answer(outcome)
    }

    fn admit(
        &mut self,
        library: LibraryId,
        request: &AdmissionRequest,
    ) -> ServerAnswer<AdmissionCounterReply> {
        let outcome = self.active(library).and_then(|active| {
            registration_refusal(&request.device).map_or_else(|| active.access.admit(request), Err)
        });
        self.answer(outcome)
    }

    fn challenge(
        &mut self,
        library: LibraryId,
        request: &ChallengeRequest,
    ) -> ServerAnswer<ChallengeReply> {
        let now = self.now;
        let outcome = match self.libraries.get_mut(&library) {
            Some(LibraryState::Active(active)) => {
                Ok(active.access.challenge(request, now, &mut self.entropy))
            }
            _ => Err(ErrorReply::NotFound),
        };
        self.answer(outcome)
    }

    fn session(
        &mut self,
        library: LibraryId,
        request: &SessionRequest,
    ) -> ServerAnswer<SessionReply> {
        let now = self.now;
        let outcome = match self.libraries.get_mut(&library) {
            Some(LibraryState::Active(active)) => {
                active.access.session(request, now, &mut self.entropy)
            }
            _ => Err(ErrorReply::NotFound),
        };
        self.answer(outcome)
    }

    fn prepare(&mut self, signed: SignedIn) -> ServerAnswer<PrepareReply> {
        let outcome = self.signed(signed).map(|(active, device_id)| PrepareReply {
            library: signed.library,
            generation: active.records.generation(),
            device_id,
        });
        self.answer(outcome)
    }

    fn pull(&mut self, signed: SignedIn, request: &PullRequest) -> ServerAnswer<PullReply> {
        let outcome = self
            .signed(signed)
            .and_then(|(active, _)| active.records.pull(request.cursor));
        let pull_reply_lost = std::mem::take(&mut self.lose_next_pull_reply);
        let answer = self.answer(outcome);
        if pull_reply_lost {
            return Err(ServerFailure::NoReply);
        }
        answer
    }

    fn fetch_records(
        &mut self,
        signed: SignedIn,
        request: &FetchRequest,
    ) -> ServerAnswer<FetchReply> {
        let outcome = self
            .signed(signed)
            .and_then(|(active, _)| active.records.fetch(request));
        self.answer(outcome)
    }

    fn push(&mut self, signed: SignedIn, request: &PushRequest) -> ServerAnswer<PushReply> {
        let outcome = self.pushed(signed, request);
        self.answer(outcome)
    }

    fn delete_library(&mut self, signed: SignedIn) -> ServerAnswer<OkReply> {
        let outcome = self.deleted(signed);
        self.answer(outcome)
    }

    fn open_socket(&mut self, signed: SignedIn) -> ServerAnswer<SocketId> {
        let outcome = self.opened_socket(signed);
        self.answer(outcome)
    }

    fn socket_events(&mut self, socket: SocketId, _wait: Duration) -> Vec<SocketEvent> {
        usize::try_from(socket.0)
            .ok()
            .and_then(|index| self.sockets.get_mut(index))
            .map(|socket| socket.events.drain(..).collect())
            .unwrap_or_default()
    }
}
