//! The tests of `notebook-sync-net`: where a program finds the server, the backoff, the link that wakes the app,
//! replies a bad server sends, the system's time as a timestamp, a sync thread on a clock the test moves against a
//! scripted server on a local port, and, against the real Worker under `wrangler dev`, which only `livetree task
//! sync-worker` runs (`.config/nextest.toml`), the network client keeping the contract and two sync threads syncing
//! through it.
//!
//! `ThreadLink`, `AppOutbox` and `Arrival` are public so that `engine_link` reaches the link the sync thread hands
//! the app with no server: only `start_sync_thread` builds one otherwise. `SystemSources::timestamp_of` is public so
//! that `system_sources` gives it a clock set before the epoch and one past the largest timestamp, which the
//! system's clock cannot be made to show. `SyncServerAddress::for_build` is public so that `server_address` gives
//! it the address built in and the kind of build, which `for_program` takes from how the test program was built.
//! `NetworkServer::with_ping_interval` is public so that `server_socket` sees a socket ping within a test's time,
//! where `new` waits the whole `PING_INTERVAL`.

mod backoff;
mod devices;
mod engine_link;
mod real_worker;
mod replies_of_a_bad_server;
mod scripted_server;
mod server_address;
mod server_socket;
mod sync_thread;
mod system_sources;
mod test_clock;
