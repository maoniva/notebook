use sync_protocol::{LibraryAction, LibraryId, Route};

fn library() -> LibraryId {
    LibraryId::parse("AAECAwQFBgcICQoLDA0ODw").unwrap_or_else(|| panic!("a library id"))
}

fn routes() -> Vec<Route> {
    let library = library();
    let mut routes = vec![Route::Health];
    routes.extend(
        [
            LibraryAction::Claim,
            LibraryAction::Delete,
            LibraryAction::Prepare,
            LibraryAction::Challenge,
            LibraryAction::Session,
            LibraryAction::Pull,
            LibraryAction::FetchRecords,
            LibraryAction::Push,
            LibraryAction::RecoveryCounter,
            LibraryAction::Recover,
            LibraryAction::Socket,
        ]
        .map(|action| Route::Library { library, action }),
    );
    routes
}

#[test]
fn every_route_has_one_endpoint() {
    let endpoints: Vec<String> = routes()
        .iter()
        .map(|route| {
            let endpoint = route.endpoint();
            format!("{} {}", endpoint.method.as_str(), endpoint.path)
        })
        .collect();

    assert_eq!(
        endpoints,
        [
            "GET /health",
            "POST /lib/AAECAwQFBgcICQoLDA0ODw/claim",
            "DELETE /lib/AAECAwQFBgcICQoLDA0ODw",
            "GET /lib/AAECAwQFBgcICQoLDA0ODw/prepare",
            "POST /lib/AAECAwQFBgcICQoLDA0ODw/auth/challenge",
            "POST /lib/AAECAwQFBgcICQoLDA0ODw/auth/session",
            "POST /lib/AAECAwQFBgcICQoLDA0ODw/pull",
            "POST /lib/AAECAwQFBgcICQoLDA0ODw/records",
            "POST /lib/AAECAwQFBgcICQoLDA0ODw/push",
            "GET /lib/AAECAwQFBgcICQoLDA0ODw/recovery",
            "POST /lib/AAECAwQFBgcICQoLDA0ODw/recover",
            "GET /lib/AAECAwQFBgcICQoLDA0ODw/socket",
        ]
    );
}

#[test]
fn every_endpoint_parses_back_to_its_route() {
    let parsed: Vec<Option<Route>> = routes()
        .iter()
        .map(|route| {
            let endpoint = route.endpoint();
            Route::parse(endpoint.method.as_str(), &endpoint.path)
        })
        .collect();

    assert_eq!(parsed, routes().into_iter().map(Some).collect::<Vec<_>>());
}

#[test]
fn unknown_paths_wrong_methods_malformed_ids_and_cut_routes_do_not_route() {
    let requests = [
        ("GET", "/lib/AAECAwQFBgcICQoLDA0ODw/push"),
        ("POST", "/lib/AAECAwQFBgcICQoLDA0ODx/prepare"),
        ("GET", "/lib/short/prepare"),
        ("GET", "/lib/AAECAwQFBgcICQoLDA0ODw/prepare/extra"),
        ("GET", "/"),
        ("POST", "/lib/AAECAwQFBgcICQoLDA0ODw/reset"),
        ("GET", "/lib/AAECAwQFBgcICQoLDA0ODw/devices"),
        (
            "PUT",
            "/lib/AAECAwQFBgcICQoLDA0ODw/blob/ICEiIyQlJicoKSorLC0uLw",
        ),
        ("POST", "/link/claim"),
        ("DELETE", "/lib/AAECAwQFBgcICQoLDA0ODw/"),
    ];

    assert_eq!(
        requests.map(|(method, path)| Route::parse(method, path)),
        [None; 10]
    );
}
