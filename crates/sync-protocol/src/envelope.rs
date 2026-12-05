use aes_gcm::aead::{Aead, Payload};
use aes_gcm::{Aes256Gcm, KeyInit, Nonce};

use crate::byte_fields::secret_debug;

const ENVELOPE_FORMAT: u8 = 1;

const NONCE_LENGTH: usize = 12;

/// How many bytes an envelope adds to its plaintext: the format byte, the nonce and the tag.
pub const ENVELOPE_OVERHEAD: usize = 1 + NONCE_LENGTH + 16;

/// A key derived from the sealing root for one use, which seals and opens envelopes.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Subkey([u8; 32]);

secret_debug!(Subkey);

impl Subkey {
    pub(crate) const fn new(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }

    /// The bytes, public only so that the tests can hold them to the derived-key vectors of
    /// `docs/design/sync.md`, which nothing else the key does shows.
    #[must_use]
    pub const fn bytes(&self) -> &[u8; 32] {
        &self.0
    }

    fn cipher(&self) -> Aes256Gcm {
        Aes256Gcm::new(&self.0.into())
    }

    /// `plaintext` sealed with AES-256-GCM under `nonce` and bound to `associated`:
    /// `01 ‖ nonce ‖ ciphertext ‖ tag`, 29 bytes longer than the plaintext.
    ///
    /// # Panics
    ///
    /// Never: AES-GCM refuses only a plaintext of more than 64 GiB, which nothing here is given.
    #[must_use]
    pub fn seal(&self, nonce: [u8; NONCE_LENGTH], plaintext: &[u8], associated: &[u8]) -> Vec<u8> {
        let sealed = self
            .cipher()
            .encrypt(
                &Nonce::from(nonce),
                Payload {
                    msg: plaintext,
                    aad: associated,
                },
            )
            .expect("AES-GCM seals anything shorter than 64 GiB");
        [[ENVELOPE_FORMAT].as_slice(), &nonce, &sealed].concat()
    }

    /// The plaintext of `envelope`, or `None` when it is shorter than an empty one, has another format byte, or was
    /// not sealed under this subkey bound to `associated`.
    #[must_use]
    pub fn open(&self, envelope: &[u8], associated: &[u8]) -> Option<Vec<u8>> {
        if envelope.len() < ENVELOPE_OVERHEAD || envelope[0] != ENVELOPE_FORMAT {
            return None;
        }
        let nonce: [u8; NONCE_LENGTH] = envelope[1..=NONCE_LENGTH].try_into().ok()?;
        let sealed = &envelope[1 + NONCE_LENGTH..];
        self.cipher()
            .decrypt(
                &Nonce::from(nonce),
                Payload {
                    msg: sealed,
                    aad: associated,
                },
            )
            .ok()
    }
}
