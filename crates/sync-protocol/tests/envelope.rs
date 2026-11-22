use sync_protocol::{LibraryId, SealingRoot};

use crate::{counting_from, from_hex, hex, vector_key, vector_library};

const NAME: &[u8] = b"block.0190a4b2-6c00-7000-8000-000000000001";

const NONCE: [u8; 12] = [7; 12];

fn vector_root() -> SealingRoot {
    SealingRoot::derive(&vector_key(), vector_library())
}

fn changed(envelope: &[u8], index: usize, byte: u8) -> Vec<u8> {
    let mut copy = envelope.to_vec();
    copy[index] = byte;
    copy
}

#[test]
fn a_sealed_payload_opens_with_the_same_subkey_and_record_name() {
    let subkey = vector_root().payload_subkey();
    let envelope = subkey.seal(NONCE, b"hello", NAME);

    assert_eq!(
        (envelope.len(), envelope[0], subkey.open(&envelope, NAME)),
        (34, 1, Some(b"hello".to_vec()))
    );
}

#[test]
fn a_flipped_bit_another_name_subkey_library_or_version_byte_and_a_short_envelope_are_refused() {
    let root = vector_root();
    let subkey = root.payload_subkey();
    let envelope = subkey.seal(NONCE, b"hello", NAME);
    let other_library =
        SealingRoot::derive(&vector_key(), LibraryId::new(counting_from(0x20))).payload_subkey();

    assert_eq!(
        [
            subkey.open(&changed(&envelope, 20, envelope[20] ^ 1), NAME),
            subkey.open(&envelope, b"block.0190a4b2-6c00-7000-8000-000000000002"),
            root.device_subkey().open(&envelope, NAME),
            other_library.open(&envelope, NAME),
            subkey.open(&changed(&envelope, 0, 2), NAME),
            subkey.open(&envelope[..28], NAME),
        ],
        [None, None, None, None, None, None]
    );
}

#[test]
fn the_block_payload_sealed_matches_the_vector_and_opens_back() {
    let payload = from_hex(concat!(
        "01",
        "0190a4b26c0070008000000000000002",
        "00",
        "00",
        "00",
        "0100",
        "80",
        "0b000000",
        "48656c6c6f20776f726c64",
        "09000000",
        "000000000500000001",
    ));
    let sealed = concat!(
        "01070707070707070707070707092d78d17bf09cee5086ce429a6b320536d54bac32ee35e0dec8feec6da699acfa4c17141f",
        "9c2bb29d310232ee780a2eac93469402d9f88b4779a12a3d1f2c0761bd7a",
    );
    let subkey = vector_root().payload_subkey();

    assert_eq!(
        (
            payload.len(),
            hex(&subkey.seal(NONCE, &payload, NAME)),
            subkey.open(&from_hex(sealed), NAME)
        ),
        (51, sealed.to_owned(), Some(payload.clone()))
    );
}
