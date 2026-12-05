use std::net::TcpListener;
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};

use notebook_sync_net::{NetworkServer, SyncServerAddress};
use sync_protocol::{LibraryId, SessionToken, SignedIn, SocketEvent, SyncServer};
use tungstenite::Message;

const SIGNED: SignedIn = SignedIn {
    library: LibraryId::new([7; 16]),
    token: SessionToken::new([9; 32]),
};

/// A server whose ping interval is `ping_interval`, reaching a WebSocket listener that upgrades one socket and
/// passes on each text frame the device sends.
fn server_with_a_listener(ping_interval: Duration) -> (NetworkServer, Receiver<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
    let port = listener.local_addr().expect("its address").port();
    let (frames, received) = mpsc::channel();
    thread::spawn(move || {
        let Ok((stream, _)) = listener.accept() else {
            return;
        };
        let Ok(mut websocket) = tungstenite::accept(stream) else {
            return;
        };
        while let Ok(message) = websocket.read() {
            if let Message::Text(text) = message
                && frames.send(text.as_str().to_owned()).is_err()
            {
                return;
            }
        }
    });
    let address =
        SyncServerAddress::parse(&format!("http://127.0.0.1:{port}")).expect("an address");
    (
        NetworkServer::with_ping_interval(address, ping_interval),
        received,
    )
}

#[test]
fn a_quiet_socket_sends_the_ping_once_its_interval_passes() {
    let (mut server, frames) = server_with_a_listener(Duration::from_millis(50));
    let socket = server.open_socket(SIGNED).expect("the socket opens");
    let hello = frames
        .recv_timeout(Duration::from_secs(5))
        .expect("the hello");
    assert!(hello.starts_with(r#"{"type":"hello","#), "{hello}");

    assert_eq!(server.socket_events(socket, Duration::from_millis(80)), []);
    assert_eq!(
        frames.recv_timeout(Duration::from_secs(5)).as_deref(),
        Ok(r#"{"type":"ping"}"#)
    );
}

#[test]
fn the_socket_s_stopper_ends_a_wait_for_its_events_with_its_close() {
    let (mut server, _frames) = server_with_a_listener(Duration::from_secs(30));
    let socket = server.open_socket(SIGNED).expect("the socket opens");
    let stopper = server.socket_stopper(socket).expect("a stopper");
    let stopping = thread::spawn(move || {
        thread::sleep(Duration::from_millis(50));
        stopper.stop();
    });

    let waited = Instant::now();
    assert_eq!(
        server.socket_events(socket, Duration::from_secs(20)),
        [SocketEvent::Closed { code: None }]
    );
    assert!(
        waited.elapsed() < Duration::from_secs(10),
        "{:?}",
        waited.elapsed()
    );
    stopping.join().expect("the stopper ran");
}
