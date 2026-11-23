//! Against the real Worker under `wrangler dev`, whose address `NOTEBOOK_SYNC_WORKER` gives: the contract scenarios
//! through the network client, and two devices' sync threads syncing through it while one's network is cut.

mod contract;
mod devices;
mod network;
mod syncing;

const WORKER_VARIABLE: &str = "NOTEBOOK_SYNC_WORKER";

fn worker_address() -> String {
    std::env::var(WORKER_VARIABLE).unwrap_or_else(|_| {
        panic!("{WORKER_VARIABLE} names no Worker; run these through `livetree task sync-worker`")
    })
}
