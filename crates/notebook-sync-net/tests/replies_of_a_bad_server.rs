use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::thread;

use notebook_sync_net::{NetworkServer, SyncServerAddress};
use sync_protocol::{
    Cursor, Generation, LibraryId, PullRequest, Sequence, ServerFailure, SessionToken, SignedIn,
    SyncServer,
};

const SIGNED: SignedIn = SignedIn {
    library: LibraryId::new([7; 16]),
    token: SessionToken::new([9; 32]),
};

/// A server on this machine that answers its one connection with `reply` after reading the request's headers, and
/// then holds the connection open until the client goes.
fn server_answering(reply: Vec<u8>) -> NetworkServer {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
    let port = listener.local_addr().expect("its address").port();
    thread::spawn(move || {
        let Ok((stream, _)) = listener.accept() else {
            return;
        };
        answer_once(stream, &reply);
    });
    let address =
        SyncServerAddress::parse(&format!("http://127.0.0.1:{port}")).expect("an address");
    NetworkServer::new(address)
}

fn answer_once(mut stream: TcpStream, reply: &[u8]) {
    let mut reader = BufReader::new(stream.try_clone().expect("a second handle"));
    let mut line = String::new();
    while reader.read_line(&mut line).is_ok_and(|read| read > 2) {
        line.clear();
    }
    let _sent = stream.write_all(reply);
    let mut rest = Vec::new();
    let _ended = std::io::Read::read_to_end(&mut reader, &mut rest);
}

#[test]
fn a_refused_socket_whose_reply_claims_an_endless_body_is_a_broken_protocol_and_reads_no_more() {
    let mut server = server_answering(
        b"HTTP/1.1 401 Unauthorized\r\nContent-Length: 18446744073709551615\r\n\r\n{\"error\":\"unauthorized\"}"
            .to_vec(),
    );
    let failure = server.open_socket(SIGNED).expect_err("the socket is refused");
    assert_eq!(
        failure,
        ServerFailure::BrokeProtocol(
            "the refused socket's reply claims 18446744073709551615 bytes, more than 16777216".to_owned()
        )
    );
}

#[test]
fn a_long_reply_that_is_no_refusal_is_a_broken_protocol_that_keeps_only_its_start() {
    let body = "x".repeat(1_000_000);
    let mut reply = format!(
        "HTTP/1.1 500 Internal Server Error\r\nContent-Length: {}\r\n\r\n",
        body.len()
    )
    .into_bytes();
    reply.extend(body.as_bytes());
    let mut server = server_answering(reply);
    let request = PullRequest {
        cursor: Cursor {
            generation: Generation::SMALLEST,
            seq: Sequence::SMALLEST,
            floor: Sequence::SMALLEST,
        },
    };
    let Err(ServerFailure::BrokeProtocol(reason)) = server.pull(SIGNED, &request) else {
        panic!("a reply that is no refusal breaks the protocol");
    };
    assert!(reason.starts_with("status 500: "), "{reason}");
    assert!(reason.ends_with("xxxxxxxx…"), "{reason}");
    assert!(reason.chars().count() <= 400, "{} characters", reason.chars().count());
}
