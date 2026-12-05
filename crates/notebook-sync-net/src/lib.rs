//! The sync engine's end of the sync contract in the programs: the sync thread, which runs `notebook-sync`'s rounds
//! against the server and reaches the library file by part work ([`start_sync_thread`]), and the socket thread,
//! which keeps the WebSocket that says when another device changed something. Requests go over HTTPS through ureq
//! and the socket through tungstenite, with TLS through rustls, ring and the platform's own certificate check
//! ([`NetworkServer`]), and each failure is tried again after its [`Backoff`].
//!
//! A program finds the server's address with [`SyncServerAddress::for_program`] and starts the engine with
//! [`start_program_sync`]; the engine takes the time and random bytes from the system ([`SystemSources`]). `docs/design/sync.md`, "The sync thread", holds the design.

mod backoff;
mod engine_link;
mod network_server;
mod server_address;
mod server_socket;
mod sync_thread;
mod sync_thread_clock;
mod system_sources;
mod tls;

use std::fmt;

pub use backoff::{
    Backoff, FIRST_FAILING_WAIT, FIRST_UNREACHED_WAIT, LONGEST_FAILING_WAIT, LONGEST_UNREACHED_WAIT,
};
pub use engine_link::{AppOutbox, Arrival, SocketNews, ThreadLink};
pub use network_server::{CONNECT_TIMEOUT, NetworkServer, REQUEST_TIMEOUT, USER_AGENT};
pub use notebook_sync::SYNC_FILE_PART;
pub use server_address::{
    AddressSource, BUILT_IN_ADDRESS_VARIABLE, NotAnAddress, SERVER_ADDRESS_VARIABLE,
    SyncServerAddress,
};
pub use server_socket::{PING_INTERVAL, SocketStopper};
pub use sync_thread::{KEY_STORE_READ_INTERVAL, start_sync_thread};
pub use sync_thread_clock::{SyncThreadClock, SystemClock};
pub use system_sources::SystemSources;

use notebook_store::PartWorkSender;
use notebook_sync_contract::SyncEngine;

/// Why a program that has a sync server's address syncs nothing.
#[derive(Debug)]
pub enum ProgramSyncRefused {
    /// The address does not parse.
    Address(NotAnAddress),
    /// The sync thread cannot start.
    Thread(std::io::Error),
}

impl fmt::Display for ProgramSyncRefused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Address(refused) => write!(f, "sync is off: {refused}"),
            Self::Thread(error) => write!(f, "sync is off: the sync thread cannot start: {error}"),
        }
    }
}

impl std::error::Error for ProgramSyncRefused {}

/// A program's sync engine, and where its server's address came from, which decides its key stores
/// ([`AddressSource`]).
#[derive(Debug)]
pub struct ProgramSync {
    /// The app's end of the engine.
    pub engine: SyncEngine,
    /// Where the server's address came from.
    pub address_source: AddressSource,
}

impl ProgramSync {
    /// Whether the address is a developer's, from the environment, whose program syncs through the test key stores.
    #[must_use]
    pub fn has_a_developers_address(&self) -> bool {
        self.address_source == AddressSource::TheEnvironment
    }
}

/// Starts a sync engine with the server [`SERVER_ADDRESS_VARIABLE`] names, in any build, as a test program does, or
/// returns `None` when it names none.
///
/// # Errors
///
/// Says why a program with an address syncs nothing.
pub fn start_test_program_sync(
    part_work: PartWorkSender,
) -> Result<Option<SyncEngine>, ProgramSyncRefused> {
    let Ok(address) = std::env::var(SERVER_ADDRESS_VARIABLE) else {
        return Ok(None);
    };
    let address = SyncServerAddress::parse(&address).map_err(ProgramSyncRefused::Address)?;
    start_sync_thread(address, part_work, SystemClock)
        .map(Some)
        .map_err(ProgramSyncRefused::Thread)
}

/// Starts the program's sync engine, or returns `None` when the program has no server address and syncs nothing.
///
/// The engine syncs the library file reached through `part_work` with the server address
/// [`SyncServerAddress::for_program`] finds, joining the oldest library whose key the host's key store holds, or
/// starting one.
///
/// # Errors
///
/// Says why a program with an address syncs nothing.
pub fn start_program_sync(
    part_work: PartWorkSender,
) -> Result<Option<ProgramSync>, ProgramSyncRefused> {
    let developer_address = std::env::var(SERVER_ADDRESS_VARIABLE).ok();
    let Some((address, address_source)) =
        SyncServerAddress::for_program(developer_address.as_deref())
            .map_err(ProgramSyncRefused::Address)?
    else {
        return Ok(None);
    };
    start_sync_thread(address, part_work, SystemClock)
        .map(|engine| {
            Some(ProgramSync {
                engine,
                address_source,
            })
        })
        .map_err(ProgramSyncRefused::Thread)
}
