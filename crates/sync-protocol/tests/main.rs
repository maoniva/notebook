//! Tests of `sync-protocol` through its public interface, against the literal values of `docs/design/sync.md` and
//! the ported tests of the Solid rewrite.

mod admission;
mod base64url;
mod device;
mod envelope;
mod keys;

use sync_protocol::{LibraryId, LibraryKey};

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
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

/// The library id `00 01 … 0f` of the design note's vectors.
fn vector_library() -> LibraryId {
    LibraryId::new(counting_from(0))
}

/// The library key `10 11 … 1f` of the design note's vectors.
fn vector_key() -> LibraryKey {
    LibraryKey::new(counting_from(0x10))
}
