//! The contract scenarios against the in-memory server, and against the real Worker under `wrangler dev` through a
//! plain HTTP client, which only `livetree task sync-worker` runs (`.config/nextest.toml`).

mod memory_server;
mod real_worker;
mod socket_frames;
mod worker_test_build;

macro_rules! contract_scenarios {
    ($server:expr) => {
        sync_test_server::for_every_scenario!(contract_scenarios!(@each $server));
    };
    (@each $server:expr; $($module:ident::$name:ident),* $(,)?) => {
        $(
            #[test]
            fn $name() {
                let mut server = $server;
                sync_test_server::contract::$name(&mut server);
            }
        )*
    };
}

use contract_scenarios;
