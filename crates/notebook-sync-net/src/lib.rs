//! The sync engine's end of the sync contract in the programs: the sync thread, which runs `notebook-sync`'s rounds
//! against the server and reaches the library file by part work ([`start_sync_thread`]), and the socket thread,
//! which keeps the WebSocket that says when another device changed something. Requests go over HTTPS through ureq
//! and the socket through tungstenite, with TLS through rustls, ring and the platform's own certificate check
//! ([`NetworkServer`]), and each failure is tried again after its [`Backoff`].
//!
//! A program finds the server's address with [`SyncServerAddress::for_program`] and starts the engine with
//! [`start_program_sync`]. `docs/design/sync.md`, "The sync thread", holds the design.

mod backoff;
mod development_access;
mod engine_link;
mod network_server;
mod server_address;
mod server_socket;
mod sync_thread;
mod tls;

use std::fmt;
use std::path::PathBuf;

pub use backoff::{
    Backoff, FIRST_FAILING_WAIT, FIRST_UNREACHED_WAIT, LONGEST_FAILING_WAIT, LONGEST_UNREACHED_WAIT,
};
pub use development_access::{ACCESS_FILE_VARIABLE, AccessRefused, DevelopmentAccess};
pub use network_server::{CONNECT_TIMEOUT, NetworkServer, REQUEST_TIMEOUT, USER_AGENT};
pub use notebook_sync::SYNC_FILE_PART;
pub use server_address::{
    BUILT_IN_ADDRESS_VARIABLE, NotAnAddress, SERVER_ADDRESS_VARIABLE, SyncServerAddress,
};
pub use server_socket::{PING_INTERVAL, SocketStopper};
pub use sync_thread::start_sync_thread;

use notebook_store::PartWorkSender;
use notebook_sync_contract::SyncEngine;

/// Why a program that has a sync server's address syncs nothing.
#[derive(Debug)]
pub enum ProgramSyncRefused {
    /// The address does not parse.
    Address(NotAnAddress),
    /// No access was given: the engine cannot join a library itself yet.
    NoAccess,
    /// The access file cannot be used.
    Access(AccessRefused),
    /// The sync thread cannot start.
    Thread(std::io::Error),
}

impl fmt::Display for ProgramSyncRefused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Address(refused) => write!(f, "sync is off: {refused}"),
            Self::NoAccess => write!(
                f,
                "sync is off: {ACCESS_FILE_VARIABLE} names no access file, and joining a library is not built"
            ),
            Self::Access(refused) => write!(f, "sync is off: {refused}"),
            Self::Thread(error) => write!(f, "sync is off: the sync thread cannot start: {error}"),
        }
    }
}

impl std::error::Error for ProgramSyncRefused {}

/// Starts the program's sync engine, or returns `None` when the program has no server address and syncs nothing.
///
/// The engine syncs the library file reached through `part_work` with the server address
/// [`SyncServerAddress::for_program`] finds, as the device whose access is in the file [`ACCESS_FILE_VARIABLE`]
/// names.
///
/// # Errors
///
/// Says why a program with an address syncs nothing.
pub fn start_program_sync(
    part_work: PartWorkSender,
) -> Result<Option<SyncEngine>, ProgramSyncRefused> {
    let developer_address = std::env::var(SERVER_ADDRESS_VARIABLE).ok();
    let Some(address) = SyncServerAddress::for_program(developer_address.as_deref())
        .map_err(ProgramSyncRefused::Address)?
    else {
        return Ok(None);
    };
    let access_file = std::env::var_os(ACCESS_FILE_VARIABLE)
        .map(PathBuf::from)
        .ok_or(ProgramSyncRefused::NoAccess)?;
    let access = DevelopmentAccess::read(&access_file).map_err(ProgramSyncRefused::Access)?;
    start_sync_thread(address, access.sync_access(), part_work)
        .map(Some)
        .map_err(ProgramSyncRefused::Thread)
}
