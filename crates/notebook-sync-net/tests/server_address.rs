use notebook_sync_net::{AddressSource, NotAnAddress, SyncServerAddress};

#[test]
fn a_local_worker_s_address_names_its_port_and_no_tls() {
    let address = SyncServerAddress::parse("http://127.0.0.1:8787\n").expect("an address");
    assert_eq!(
        (
            address.is_secure(),
            address.host(),
            address.port(),
            address.request_url("/lib/x/pull"),
            address.socket_url("/lib/x/socket"),
        ),
        (
            false,
            "127.0.0.1",
            8787,
            "http://127.0.0.1:8787/lib/x/pull".to_owned(),
            "ws://127.0.0.1:8787/lib/x/socket".to_owned(),
        )
    );
}

#[test]
fn a_deployed_worker_s_address_goes_over_tls_on_its_usual_port() {
    let address =
        SyncServerAddress::parse("https://notebook-sync.example.workers.dev/").expect("an address");
    assert_eq!(
        (
            address.is_secure(),
            address.port(),
            address.request_url("/health"),
            address.socket_url("/lib/x/socket"),
        ),
        (
            true,
            443,
            "https://notebook-sync.example.workers.dev/health".to_owned(),
            "wss://notebook-sync.example.workers.dev/lib/x/socket".to_owned(),
        )
    );
}

#[test]
fn an_address_with_another_scheme_a_path_or_no_host_is_refused() {
    let refused: Vec<_> = [
        "ftp://example.com",
        "https://example.com/sync",
        "https://",
        "http://:8787",
        "http://example.com:port",
        "example.com",
    ]
    .into_iter()
    .map(SyncServerAddress::parse)
    .collect();
    assert_eq!(
        refused,
        vec![
            Err(NotAnAddress("ftp://example.com".to_owned())),
            Err(NotAnAddress("https://example.com/sync".to_owned())),
            Err(NotAnAddress("https://".to_owned())),
            Err(NotAnAddress("http://:8787".to_owned())),
            Err(NotAnAddress("http://example.com:port".to_owned())),
            Err(NotAnAddress("example.com".to_owned())),
        ]
    );
}

const DEVELOPER_ADDRESS: &str = "http://127.0.0.1:8787";
const BUILT_IN_ADDRESS: &str = "https://notebook-sync.example.workers.dev";
const DEBUG_BUILD: bool = true;
const RELEASE_BUILD: bool = false;

fn address(text: &str) -> SyncServerAddress {
    SyncServerAddress::parse(text).expect("an address")
}

#[test]
fn a_debug_build_given_an_address_at_launch_syncs_with_it_and_says_it_came_from_the_environment() {
    assert_eq!(
        SyncServerAddress::for_build(Some(DEVELOPER_ADDRESS), Some(BUILT_IN_ADDRESS), DEBUG_BUILD),
        Ok(Some((
            address(DEVELOPER_ADDRESS),
            AddressSource::TheEnvironment
        )))
    );
}

#[test]
fn a_release_build_given_an_address_at_launch_syncs_with_the_one_built_in() {
    assert_eq!(
        SyncServerAddress::for_build(
            Some(DEVELOPER_ADDRESS),
            Some(BUILT_IN_ADDRESS),
            RELEASE_BUILD
        ),
        Ok(Some((address(BUILT_IN_ADDRESS), AddressSource::BuiltIn)))
    );
}

#[test]
fn a_debug_build_given_a_blank_address_at_launch_syncs_with_the_one_built_in() {
    assert_eq!(
        SyncServerAddress::for_build(Some("  "), Some(BUILT_IN_ADDRESS), DEBUG_BUILD),
        Ok(Some((address(BUILT_IN_ADDRESS), AddressSource::BuiltIn)))
    );
    assert_eq!(
        SyncServerAddress::for_build(Some(""), Some(BUILT_IN_ADDRESS), DEBUG_BUILD),
        Ok(Some((address(BUILT_IN_ADDRESS), AddressSource::BuiltIn)))
    );
}

#[test]
fn a_program_built_with_no_address_and_given_none_syncs_nothing() {
    assert_eq!(
        SyncServerAddress::for_build(None, None, DEBUG_BUILD),
        Ok(None)
    );
    assert_eq!(
        SyncServerAddress::for_build(Some("  "), None, DEBUG_BUILD),
        Ok(None)
    );
    assert_eq!(
        SyncServerAddress::for_build(None, Some(" "), RELEASE_BUILD),
        Ok(None)
    );
}

#[test]
fn an_address_given_at_launch_that_does_not_parse_is_refused_rather_than_replaced() {
    assert_eq!(
        SyncServerAddress::for_build(Some("127.0.0.1:8787"), Some(BUILT_IN_ADDRESS), DEBUG_BUILD),
        Err(NotAnAddress("127.0.0.1:8787".to_owned()))
    );
}
