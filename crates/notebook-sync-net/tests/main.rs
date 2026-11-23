//! The tests of `notebook-sync-net`: where a program finds the server, the backoff, the access file, and, against
//! the real Worker under `wrangler dev`, which only `livetree task sync-worker` runs (`.config/nextest.toml`), the
//! network client keeping the contract and two sync threads syncing through it.

mod backoff;
mod development_access;
mod real_worker;
mod server_address;
