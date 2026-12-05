use notebook_sync_net::{NetworkServer, SyncServerAddress};
use sync_test_server::contract::{EVERY_SCENARIO, WorkerTestBuild};

use crate::real_worker::worker_address;

pub fn worker_over_network() -> WorkerTestBuild<NetworkServer> {
    let address = worker_address();
    let server =
        NetworkServer::new(SyncServerAddress::parse(&address).expect("the Worker's address"));
    let hook_address = address.trim_end_matches('/').to_owned();
    WorkerTestBuild::new(server, move |path| {
        let reply = ureq::get(format!("{hook_address}{path}"))
            .call()
            .unwrap_or_else(|failure| panic!("the Worker's test hook {path}: {failure}"));
        assert_eq!(
            reply.status().as_u16(),
            204,
            "the Worker's test hook {path}"
        );
    })
}

#[test]
fn the_network_client_keeps_every_contract_scenario_with_the_worker() {
    for (name, scenario) in EVERY_SCENARIO {
        let mut server = worker_over_network();
        let ran = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| scenario(&mut server)));
        assert!(ran.is_ok(), "{name} failed through the network client");
    }
}
