//! The sync server in memory, for tests: the Worker's rules on records, versions, tombstones, pages, cursors, quota,
//! throttling, admission and sessions, behind `SyncServer`, with knobs a test turns. And the contract scenarios of
//! `docs/design/sync.md`, "Testing", which it and the real Worker under `wrangler dev` pass alike.

/// The contract scenarios, and the knobs a server turns for them.
pub mod contract;
mod memory;

pub use memory::{MemoryServer, ServerSettings};
