use std::net::TcpStream;
use std::time::Duration;

use notebook_sync_net::{NetworkServer, SyncServerAddress};
use sync_protocol::{ClientFrame, LibraryAction, PING_FRAME, PONG_FRAME, Route, to_json};
use sync_test_server::contract::{EVERY_SCENARIO, WorkerTestBuild, founded_library};
use tungstenite::stream::MaybeTlsStream;
use tungstenite::{Message, WebSocket};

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

const LIBRARY_NO_SCENARIO_USES: u8 = 200;

fn next_text(socket: &mut WebSocket<MaybeTlsStream<TcpStream>>) -> String {
    loop {
        match socket.read().expect("a frame within 5 s") {
            Message::Text(text) => return text.as_str().to_owned(),
            Message::Close(frame) => panic!("the Worker closed the socket: {frame:?}"),
            _ => {}
        }
    }
}

#[test]
fn the_worker_answers_the_device_s_ping_with_the_pong_the_device_swallows() {
    let signed = founded_library(&mut worker_over_network(), LIBRARY_NO_SCENARIO_USES);
    let path = Route::Library {
        library: signed.library,
        action: LibraryAction::Socket,
    }
    .endpoint()
    .path;
    let url = SyncServerAddress::parse(&worker_address())
        .expect("the Worker's address")
        .socket_url(&path);
    let (mut socket, _upgraded) = tungstenite::connect(url).expect("the socket opens");
    if let MaybeTlsStream::Plain(stream) = socket.get_mut() {
        stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .expect("a read timeout");
    }
    socket
        .send(Message::text(to_json(&ClientFrame::Hello {
            token: signed.token,
        })))
        .expect("the hello is sent");
    let ready = next_text(&mut socket);
    assert!(ready.starts_with(r#"{"type":"ready","#), "{ready}");

    socket
        .send(Message::text(PING_FRAME))
        .expect("the ping is sent");
    assert_eq!(next_text(&mut socket), PONG_FRAME);
}
