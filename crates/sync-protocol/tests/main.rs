//! Tests of `sync-protocol` through its public interface, against the literal values of `docs/design/sync.md` and
//! the ported tests of the Solid rewrite.

mod account;
mod admission;
mod base64url;
mod bodies;
mod device;
mod envelope;
mod keys;
mod messages;
mod routes;

use std::fmt::Write as _;

use sync_protocol::{LibraryId, LibraryKey};

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut text, byte| {
        let _ = write!(text, "{byte:02x}");
        text
    })
}

fn from_hex(text: &str) -> Vec<u8> {
    (0..text.len())
        .step_by(2)
        .map(|start| u8::from_str_radix(&text[start..start + 2], 16).unwrap_or_default())
        .collect()
}

fn counting_from<const N: usize>(first: u8) -> [u8; N] {
    std::array::from_fn(|index| first + u8::try_from(index).unwrap_or_default())
}

fn vector_library() -> LibraryId {
    LibraryId::new(counting_from(0))
}

fn vector_key() -> LibraryKey {
    LibraryKey::new(counting_from(0x10))
}
