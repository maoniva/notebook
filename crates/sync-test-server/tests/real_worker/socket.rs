use std::io::{ErrorKind, Read, Write};
use std::net::TcpStream;
use std::time::{Duration, Instant};

use sync_protocol::{
    ClientFrame, PONG_FRAME, ServerFailure, ServerFrame, SessionToken, SocketEvent, parse_json,
    to_json,
};

use crate::real_worker::http::{self, no_reply};

const TEXT_OPCODE: u8 = 1;
const CLOSE_OPCODE: u8 = 8;
const PONG_OPCODE: u8 = 10;
const FIN: u8 = 0x80;
const MASK: [u8; 4] = [0x6e, 0x6f, 0x74, 0x65];

pub struct WorkerSocket {
    stream: TcpStream,
    frames: FrameReader,
}

/// The frames of the Worker's socket as they arrive, read into events; it panics on a frame it cannot read, so that
/// a frame the Worker should not have sent fails the scenario.
#[derive(Default)]
pub struct FrameReader {
    buffer: Vec<u8>,
    closed: bool,
}

fn read_head(stream: &mut TcpStream) -> Result<Vec<u8>, ServerFailure> {
    let mut head = Vec::new();
    let mut byte = [0];
    while !head.ends_with(b"\r\n\r\n") {
        stream.read_exact(&mut byte).map_err(no_reply)?;
        head.push(byte[0]);
    }
    Ok(head)
}

fn content_length(head: &[u8]) -> usize {
    String::from_utf8_lossy(head)
        .to_lowercase()
        .lines()
        .find_map(|line| line.strip_prefix("content-length:")?.trim().parse().ok())
        .unwrap_or(0)
}

fn masked_text(text: &str) -> Vec<u8> {
    let payload = text.as_bytes();
    let mut frame = vec![0x80 | TEXT_OPCODE];
    match u16::try_from(payload.len()) {
        Ok(length) if length < 126 => frame.push(0x80 | u8::try_from(length).unwrap_or(0)),
        Ok(length) => {
            frame.push(0x80 | 0x7e);
            frame.extend_from_slice(&length.to_be_bytes());
        }
        Err(_) => {
            frame.push(0x80 | 0x7f);
            frame.extend_from_slice(&(payload.len() as u64).to_be_bytes());
        }
    }
    frame.extend_from_slice(&MASK);
    frame.extend(
        payload
            .iter()
            .enumerate()
            .map(|(index, byte)| byte ^ MASK[index % 4]),
    );
    frame
}

impl WorkerSocket {
    pub fn open(address: &str, path: &str, token: SessionToken) -> Result<Self, ServerFailure> {
        let mut stream = http::connect(address)?;
        let request = format!(
            "{}Upgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Version: 13\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\n\r\n",
            http::head("GET", address, path, None)
        );
        stream.write_all(request.as_bytes()).map_err(no_reply)?;
        let mut raw = read_head(&mut stream)?;
        let reply = http::parse_reply(&raw)?;
        if reply.status != 101 {
            let mut body = vec![0; content_length(&raw)];
            stream.read_exact(&mut body).map_err(no_reply)?;
            raw.extend(body);
            let reply = http::parse_reply(&raw)?;
            return http::answer::<()>(&reply).and(Err(ServerFailure::BrokeProtocol(
                "a refused socket answered 200".to_owned(),
            )));
        }
        let hello = to_json(&ClientFrame::Hello { token });
        stream.write_all(&masked_text(&hello)).map_err(no_reply)?;
        Ok(Self {
            stream,
            frames: FrameReader::default(),
        })
    }

    pub fn events(&mut self, wait: Duration) -> Vec<SocketEvent> {
        let deadline = Instant::now() + wait;
        let mut events = self.frames.read(&[]);
        let mut chunk = [0; 4096];
        while events.is_empty() && !self.frames.closed {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() || self.stream.set_read_timeout(Some(left)).is_err() {
                break;
            }
            match self.stream.read(&mut chunk) {
                Ok(0) => {
                    self.frames.closed = true;
                    events.push(SocketEvent::Closed { code: None });
                }
                Ok(read) => events = self.frames.read(&chunk[..read]),
                Err(error)
                    if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) =>
                {
                    break;
                }
                Err(_) => {
                    self.frames.closed = true;
                    events.push(SocketEvent::Closed { code: None });
                }
            }
        }
        events
    }
}

impl FrameReader {
    /// The events of every whole frame read so far, with `bytes` added after what came before.
    pub fn read(&mut self, bytes: &[u8]) -> Vec<SocketEvent> {
        self.buffer.extend_from_slice(bytes);
        let mut events = Vec::new();
        while !self.closed {
            let Some((first_byte, payload)) = self.take_frame() else {
                break;
            };
            let opcode = first_byte & 0x0f;
            assert!(
                first_byte & FIN != 0 && opcode != 0,
                "the Worker sent a fragment, of opcode {opcode}, which the test client does not join"
            );
            match opcode {
                TEXT_OPCODE => {
                    let text = String::from_utf8_lossy(&payload);
                    if text != PONG_FRAME {
                        let frame = parse_json::<ServerFrame>(&text).unwrap_or_else(|_| {
                            panic!(
                                "the Worker sent a text frame the test client cannot parse: {text}"
                            )
                        });
                        events.push(SocketEvent::Frame(frame));
                    }
                }
                CLOSE_OPCODE => {
                    let code = payload
                        .get(..2)
                        .map(|code| u16::from_be_bytes([code[0], code[1]]));
                    events.push(SocketEvent::Closed { code });
                    self.closed = true;
                }
                PONG_OPCODE => {}
                other => panic!(
                    "the Worker sent a frame of opcode {other}, which the test client does not read"
                ),
            }
        }
        events
    }

    fn take_frame(&mut self) -> Option<(u8, Vec<u8>)> {
        let buffer = &self.buffer;
        if buffer.len() < 2 {
            return None;
        }
        let first_byte = buffer[0];
        let masked = buffer[1] & 0x80 != 0;
        let (length, mut start) = match buffer[1] & 0x7f {
            126 if buffer.len() >= 4 => {
                (usize::from(u16::from_be_bytes([buffer[2], buffer[3]])), 4)
            }
            127 if buffer.len() >= 10 => {
                let mut bytes = [0; 8];
                bytes.copy_from_slice(&buffer[2..10]);
                (
                    usize::try_from(u64::from_be_bytes(bytes)).unwrap_or(usize::MAX),
                    10,
                )
            }
            126 | 127 => return None,
            length => (usize::from(length), 2),
        };
        let mask = if masked {
            let mask = buffer.get(start..start + 4)?.to_vec();
            start += 4;
            mask
        } else {
            vec![0; 4]
        };
        let payload: Vec<u8> = buffer
            .get(start..start.checked_add(length)?)?
            .iter()
            .enumerate()
            .map(|(index, byte)| byte ^ mask[index % 4])
            .collect();
        self.buffer.drain(..start + length);
        Some((first_byte, payload))
    }
}
