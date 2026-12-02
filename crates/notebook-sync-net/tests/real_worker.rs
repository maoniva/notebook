mod contract;
mod devices;
mod generated_run;
mod network;
mod syncing;

const WORKER_VARIABLE: &str = "NOTEBOOK_SYNC_WORKER";

fn worker_address() -> String {
    std::env::var(WORKER_VARIABLE).unwrap_or_else(|_| {
        panic!("{WORKER_VARIABLE} names no Worker; run these through `livetree task sync-worker`")
    })
}
