use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::Duration;

use notebook_sync_net::{NetworkServer, SyncServerAddress};
use sync_protocol::{
    Cursor, Generation, LibraryId, PullRequest, Sequence, ServerFailure, SessionToken, SignedIn,
    SyncServer,
};

const SIGNED: SignedIn = SignedIn {
    library: LibraryId::new([7; 16]),
    token: SessionToken::new([9; 32]),
};

fn server_answering(reply: Vec<u8>) -> NetworkServer {
    server_keeping_the_request(reply).0
}

fn server_keeping_the_request(reply: Vec<u8>) -> (NetworkServer, Receiver<Vec<String>>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
    let port = listener.local_addr().expect("its address").port();
    let (request_lines, requested) = mpsc::channel();
    thread::spawn(move || {
        let Ok((stream, _)) = listener.accept() else {
            return;
        };
        answer_once(stream, &reply, |lines| {
            let _test_ended = request_lines.send(lines);
        });
    });
    let address =
        SyncServerAddress::parse(&format!("http://127.0.0.1:{port}")).expect("an address");
    (NetworkServer::new(address), requested)
}

fn answer_once(mut stream: TcpStream, reply: &[u8], take_request: impl FnOnce(Vec<String>)) {
    let mut reader = BufReader::new(stream.try_clone().expect("a second handle"));
    let mut lines = Vec::new();
    let mut line = String::new();
    while reader.read_line(&mut line).is_ok_and(|read| read > 2) {
        lines.push(line.trim_end().to_owned());
        line.clear();
    }
    take_request(lines);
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
    let failure = server
        .open_socket(SIGNED)
        .expect_err("the socket is refused");
    assert_eq!(
        failure,
        ServerFailure::BrokeProtocol(
            "the refused socket's reply claims 18446744073709551615 bytes, more than 16777216"
                .to_owned()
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
    assert_eq!(
        reason,
        "status 500: expected value at line 1 column 1: \
         xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx\
         xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx…"
    );
}

const fn a_pull() -> PullRequest {
    PullRequest {
        cursor: Cursor {
            generation: Generation::SMALLEST,
            seq: Sequence::SMALLEST,
            floor: Sequence::SMALLEST,
        },
    }
}

fn reply_of_200_with(body: &[u8]) -> Vec<u8> {
    let mut reply =
        format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n", body.len()).into_bytes();
    reply.extend(body);
    reply
}

#[test]
fn a_reply_longer_than_16_mib_is_a_broken_protocol() {
    let body = vec![b' '; 16 * 1024 * 1024 + 1];
    let mut server = server_answering(reply_of_200_with(&body));
    assert_eq!(
        server.pull(SIGNED, &a_pull()),
        Err(ServerFailure::BrokeProtocol(
            "the reply is longer than 16777216 bytes".to_owned()
        ))
    );
}

#[test]
fn a_reply_that_is_not_utf_8_is_a_broken_protocol() {
    let mut server = server_answering(reply_of_200_with(b"{\"records\":\"\xff\"}"));
    assert_eq!(
        server.pull(SIGNED, &a_pull()),
        Err(ServerFailure::BrokeProtocol(
            "the reply is not UTF-8: invalid utf-8 sequence of 1 bytes from index 12".to_owned()
        ))
    );
}

#[test]
fn a_reply_that_is_not_http_is_a_broken_protocol() {
    let mut server = server_answering(b"SSH-2.0-OpenSSH_9.6\r\n\r\n".to_vec());
    assert_eq!(
        server.pull(SIGNED, &a_pull()),
        Err(ServerFailure::BrokeProtocol(
            "protocol: http parse fail: invalid HTTP version".to_owned()
        ))
    );
}

#[test]
fn a_server_that_cannot_be_reached_gives_no_reply() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
    let port = listener.local_addr().expect("its address").port();
    drop(listener);
    let address =
        SyncServerAddress::parse(&format!("http://127.0.0.1:{port}")).expect("an address");
    let mut server = NetworkServer::new(address);
    assert_eq!(server.pull(SIGNED, &a_pull()), Err(ServerFailure::NoReply));
}

fn user_agent_lines(request: &Receiver<Vec<String>>) -> Vec<String> {
    request
        .recv_timeout(Duration::from_secs(10))
        .expect("the request came")
        .into_iter()
        .filter_map(|line| {
            let (name, value) = line.split_once(':')?;
            name.eq_ignore_ascii_case("user-agent")
                .then(|| format!("User-Agent: {}", value.trim()))
        })
        .collect()
}

#[test]
fn a_request_says_it_comes_from_notebook() {
    let (mut server, request) = server_keeping_the_request(reply_of_200_with(b"{}"));
    let _answer = server.pull(SIGNED, &a_pull());
    assert_eq!(
        user_agent_lines(&request),
        ["User-Agent: NotebookRust/0.0.0 (sync)"]
    );
}

#[test]
fn the_socket_s_upgrade_says_it_comes_from_notebook() {
    let (mut server, request) = server_keeping_the_request(
        b"HTTP/1.1 401 Unauthorized\r\nContent-Length: 24\r\n\r\n{\"error\":\"unauthorized\"}"
            .to_vec(),
    );
    let _refused = server.open_socket(SIGNED);
    assert_eq!(
        user_agent_lines(&request),
        ["User-Agent: NotebookRust/0.0.0 (sync)"]
    );
}
