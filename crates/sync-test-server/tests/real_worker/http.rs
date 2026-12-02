use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::Duration;

use sync_protocol::{ErrorReply, ServerFailure, SessionToken, parse_json};

const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);

pub const USER_AGENT: &str = concat!("NotebookRust/", env!("CARGO_PKG_VERSION"), " (sync)");

pub struct Reply {
    pub status: u16,
    pub body: String,
}

pub fn no_reply(_lost: std::io::Error) -> ServerFailure {
    ServerFailure::NoReply
}

pub fn connect(address: &str) -> Result<TcpStream, ServerFailure> {
    let stream = TcpStream::connect(address).map_err(no_reply)?;
    stream
        .set_read_timeout(Some(REQUEST_TIMEOUT))
        .and_then(|()| stream.set_write_timeout(Some(REQUEST_TIMEOUT)))
        .map_err(no_reply)?;
    Ok(stream)
}

pub fn head(method: &str, address: &str, path: &str, token: Option<SessionToken>) -> String {
    let authorization = token
        .map(|token| format!("Authorization: Bearer {}\r\n", token.to_text()))
        .unwrap_or_default();
    format!(
        "{method} {path} HTTP/1.1\r\nHost: {address}\r\nUser-Agent: {USER_AGENT}\r\n{authorization}"
    )
}

fn chunked(mut body: &[u8]) -> Vec<u8> {
    let mut whole = Vec::new();
    loop {
        let Some(end) = body.windows(2).position(|pair| pair == b"\r\n") else {
            return whole;
        };
        let size = std::str::from_utf8(&body[..end])
            .ok()
            .and_then(|size| {
                usize::from_str_radix(size.split(';').next().unwrap_or("").trim(), 16).ok()
            })
            .unwrap_or(0);
        if size == 0 || body.len() < end + 2 + size {
            return whole;
        }
        whole.extend_from_slice(&body[end + 2..end + 2 + size]);
        body = &body[(end + 4 + size).min(body.len())..];
    }
}

pub fn parse_reply(raw: &[u8]) -> Result<Reply, ServerFailure> {
    let broke = |what: &str| ServerFailure::BrokeProtocol(what.to_owned());
    let split = raw
        .windows(4)
        .position(|window| window == b"\r\n\r\n")
        .ok_or_else(|| broke("no end of the reply's head"))?;
    let head = String::from_utf8_lossy(&raw[..split]).to_lowercase();
    let status = head
        .split(' ')
        .nth(1)
        .and_then(|status| status.parse().ok())
        .ok_or_else(|| broke("no status"))?;
    let body = &raw[split + 4..];
    let body = if head.contains("transfer-encoding: chunked") {
        chunked(body)
    } else {
        body.to_vec()
    };
    let body = String::from_utf8(body).map_err(|_not_utf8| broke("a body that is not UTF-8"))?;
    Ok(Reply { status, body })
}

pub fn send(address: &str, request_head: &str, body: Option<&str>) -> Result<Reply, ServerFailure> {
    let mut stream = connect(address)?;
    let body = body.unwrap_or("");
    let request = format!(
        "{request_head}Connection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(request.as_bytes()).map_err(no_reply)?;
    let mut raw = Vec::new();
    stream.read_to_end(&mut raw).map_err(no_reply)?;
    parse_reply(&raw)
}

pub fn answer<T: serde::de::DeserializeOwned>(reply: &Reply) -> Result<T, ServerFailure> {
    if reply.status == 200 {
        return parse_json(&reply.body)
            .map_err(|error| ServerFailure::BrokeProtocol(error.to_string()));
    }
    let refusal: ErrorReply = parse_json(&reply.body).map_err(|error| {
        ServerFailure::BrokeProtocol(format!("status {}: {error}: {}", reply.status, reply.body))
    })?;
    if refusal.http_status() == reply.status {
        Err(ServerFailure::Refused(refusal))
    } else {
        Err(ServerFailure::BrokeProtocol(format!(
            "{refusal:?} came with status {}",
            reply.status
        )))
    }
}
