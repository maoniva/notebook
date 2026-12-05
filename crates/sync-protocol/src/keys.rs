use hkdf::Hkdf;
use sha2::{Digest, Sha256};

use crate::byte_fields::{fixed_bytes, public_debug, secret_debug};
use crate::envelope::Subkey;
use crate::identifiers::LibraryId;
use crate::numbers::AdmissionCounter;

/// The secret that encrypts a library: 16 random bytes, made by the device that starts the library.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct LibraryKey([u8; 16]);

secret_debug!(LibraryKey);

impl LibraryKey {
    /// The key of these bytes.
    #[must_use]
    pub const fn new(bytes: [u8; 16]) -> Self {
        Self(bytes)
    }

    /// The bytes.
    #[must_use]
    pub const fn bytes(&self) -> &[u8; 16] {
        &self.0
    }
}

/// The key every subkey of a library is derived from: HKDF-SHA256 of the library key, salted with the library id so
/// that two libraries never share it.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct SealingRoot([u8; 32]);

secret_debug!(SealingRoot);

fn hkdf_sha256(input_key: &[u8], salt: &[u8], info: &[u8]) -> [u8; 32] {
    let mut derived = [0; 32];
    Hkdf::<Sha256>::new(Some(salt), input_key)
        .expand(info, &mut derived)
        .expect("HKDF-SHA256 gives any length up to 8,160 bytes");
    derived
}

fn library_salt(library: LibraryId) -> Vec<u8> {
    [b"notebook/root/v1".as_slice(), library.bytes()].concat()
}

/// The SHA-256 of `bytes`.
#[must_use]
pub fn sha256(bytes: &[u8]) -> [u8; 32] {
    Sha256::digest(bytes).into()
}

impl SealingRoot {
    /// The sealing root of `library` under `key`.
    #[must_use]
    pub fn derive(key: &LibraryKey, library: LibraryId) -> Self {
        Self(hkdf_sha256(&key.0, &library_salt(library), b"library"))
    }

    /// The bytes, public only so that the tests can hold them to the derived-key vectors of
    /// `docs/design/sync.md`, which nothing else the key does shows.
    #[must_use]
    pub const fn bytes(&self) -> &[u8; 32] {
        &self.0
    }

    /// The subkey that seals a record's payload, with the record name as associated data.
    #[must_use]
    pub fn payload_subkey(&self) -> Subkey {
        Subkey::new(hkdf_sha256(&self.0, b"notebook/v1", b"payload"))
    }

    /// The subkey that seals a device's label, with the device id as associated data.
    #[must_use]
    pub fn device_subkey(&self) -> Subkey {
        Subkey::new(hkdf_sha256(&self.0, b"notebook/v1", b"device"))
    }
}

fixed_bytes!(
    "The proof that admits one device to a library. Every device with the library key can work out every proof, and the server takes each only once.",
    AdmissionProof,
    32
);

secret_debug!(AdmissionProof);

fixed_bytes!(
    "What the server holds to check the next admission proof: its SHA-256.",
    AdmissionVerifier,
    32
);

public_debug!(AdmissionVerifier);

impl AdmissionProof {
    /// The proof numbered `counter` of `library` under `key`.
    #[must_use]
    pub fn derive(key: &LibraryKey, library: LibraryId, counter: AdmissionCounter) -> Self {
        let info = [b"recovery".as_slice(), &counter.to_be_bytes()].concat();
        Self(hkdf_sha256(&key.0, &library_salt(library), &info))
    }

    /// The verifier that admits this proof.
    #[must_use]
    pub fn verifier(&self) -> AdmissionVerifier {
        AdmissionVerifier(sha256(&self.0))
    }
}

impl AdmissionVerifier {
    /// Whether `proof` hashes to this verifier, compared in constant time.
    #[must_use]
    pub fn admits(&self, proof: &AdmissionProof) -> bool {
        let difference = self
            .0
            .iter()
            .zip(proof.verifier().0)
            .fold(0, |difference, (held, given)| difference | (held ^ given));
        difference == 0
    }
}
