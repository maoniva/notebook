use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(8);
const ANSWER_TIMEOUT: Duration = Duration::from_secs(20);

/// Posts `body`, a JSON document, to the listener at `listener` (`host:port`) under `name`, over plain HTTP, and
/// gives the listener's answer.
///
/// # Errors
///
/// Returns what failed, in words for the measuring screen: the address, the connection or the listener's refusal.
pub fn post_json(listener: &str, name: &str, body: &str) -> Result<String, String> {
    let name: String = name
        .chars()
        .filter(|character| character.is_ascii_alphanumeric() || *character == '-')
        .collect();
    let addresses = listener
        .to_socket_addrs()
        .map_err(|error| format!("the listener's address {listener} is not usable: {error}"))?;
    let mut last_error = format!("the listener's address {listener} names no machine");
    for address in addresses {
        match TcpStream::connect_timeout(&address, CONNECT_TIMEOUT) {
            Ok(stream) => return send(stream, listener, &name, body),
            Err(error) => last_error = format!("could not connect to {address}: {error}"),
        }
    }
    Err(last_error)
}

fn send(mut stream: TcpStream, listener: &str, name: &str, body: &str) -> Result<String, String> {
    let failed = |error: std::io::Error| format!("the post to {listener} failed: {error}");
    stream
        .set_read_timeout(Some(ANSWER_TIMEOUT))
        .map_err(failed)?;
    stream
        .set_write_timeout(Some(ANSWER_TIMEOUT))
        .map_err(failed)?;
    let head = format!(
        "POST /measurements/{name} HTTP/1.1\r\nHost: {listener}\r\nContent-Type: application/json\r\n\
         Content-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    stream.write_all(head.as_bytes()).map_err(failed)?;
    stream.write_all(body.as_bytes()).map_err(failed)?;
    stream.flush().map_err(failed)?;
    let mut answer = String::new();
    stream.read_to_string(&mut answer).map_err(failed)?;
    let status = answer.lines().next().unwrap_or("");
    let said = answer
        .split_once("\r\n\r\n")
        .map_or("", |(_, said)| said)
        .trim();
    if status.split(' ').nth(1) == Some("200") {
        Ok(said.to_owned())
    } else {
        Err(format!(
            "the listener at {listener} answered {status:?}: {said}"
        ))
    }
}
