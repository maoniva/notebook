use notebook_sync_contract::{KeyStore, KeyStoreRequest, SecretBytes};
use sync_protocol::{AdmissionCounter, AdmissionProof, DeviceKey, LibraryId, LibraryKey};

use crate::joining::{JoinOutcome, JoinStep};
use crate::sources::EngineSources;

/// The first byte of a key store item, which says the form of the bytes after it.
pub const KEY_ITEM_FORM: u8 = 1;

/// Deleting the key of `library` from the key store, which removes it from every device.
pub fn delete_library_key(library: LibraryId) -> JoinOutcome {
    JoinOutcome::Next(JoinStep::KeyStore(KeyStoreRequest::Delete {
        store: KeyStore::LibraryKeys,
        account: library.to_text(),
    }))
}

/// The admission proof of `library` that `counter` names.
pub fn proof(library: LibraryId, key: &LibraryKey, counter: AdmissionCounter) -> AdmissionProof {
    AdmissionProof::derive(key, library, counter)
}

/// A key store item's value: [`KEY_ITEM_FORM`] followed by the key's bytes.
pub fn key_item(key: &[u8]) -> SecretBytes {
    let mut value = Vec::with_capacity(key.len() + 1);
    value.push(KEY_ITEM_FORM);
    value.extend_from_slice(key);
    SecretBytes(value)
}

fn item_bytes<const N: usize>(value: &SecretBytes) -> Option<[u8; N]> {
    let (form, key) = value.0.split_first()?;
    if *form != KEY_ITEM_FORM {
        return None;
    }
    key.try_into().ok()
}

/// The library key a key store item holds, or `None` unless it is of the form this client writes.
pub fn library_key_of(value: &SecretBytes) -> Option<LibraryKey> {
    item_bytes(value).map(LibraryKey::new)
}

/// The device key a key store item holds, or `None` unless it is of the form this client writes.
pub fn device_key_of(value: &SecretBytes) -> Option<DeviceKey> {
    item_bytes(value).and_then(DeviceKey::from_scalar)
}

/// A new library id: a UUID of version 7, its first 48 bits the time in milliseconds and the rest random, so the
/// smallest id is the earliest made.
pub fn new_library_id(sources: &mut dyn EngineSources) -> LibraryId {
    let now = sources.now().get();
    let mut random = [0; 10];
    sources.fill_random(&mut random);
    let mut bytes = [0; 16];
    bytes[..6].copy_from_slice(&now.to_be_bytes()[2..]);
    bytes[6] = 0x70 | (random[0] & 0x0f);
    bytes[7] = random[1];
    bytes[8] = 0x80 | (random[2] & 0x3f);
    bytes[9..].copy_from_slice(&random[3..]);
    LibraryId::new(bytes)
}
