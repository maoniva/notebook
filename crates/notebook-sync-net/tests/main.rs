//! The tests of `notebook-sync-net`: where a program finds the server, the backoff, the link that wakes the app,
//! and, against the real Worker under `wrangler dev`, which only `livetree task sync-worker` runs
//! (`.config/nextest.toml`), the network client keeping the contract and two sync threads syncing through it.
//!
//! `ThreadLink`, `AppOutbox` and `Arrival` are public so that `engine_link` reaches the link the sync thread hands
//! the app with no server: only `start_sync_thread` builds one otherwise.

mod backoff;
mod engine_link;
mod real_worker;
mod replies_of_a_bad_server;
mod server_address;
