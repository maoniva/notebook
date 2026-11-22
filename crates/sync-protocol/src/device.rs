use p256::ecdsa::signature::{Signer, Verifier};
use p256::ecdsa::{Signature, SigningKey, VerifyingKey};
use serde::{Deserialize, Serialize};

use crate::byte_fields::{bounded_bytes, fixed_bytes, public_debug};
use crate::envelope::Subkey;
use crate::identifiers::{DeviceId, LibraryId};
use crate::keys::sha256;

const SPKI_PREFIX: [u8; 26] = [
    0x30, 0x59, 0x30, 0x13, 0x06, 0x07, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x02, 0x01, 0x06, 0x08, 0x2a,
    0x86, 0x48, 0xce, 0x3d, 0x03, 0x01, 0x07, 0x03, 0x42, 0x00,
];

const SIGNED_MESSAGE_CONTEXT: &[u8] = b"notebook/auth/v1";

fixed_bytes!(
    "A device's public key in its SPKI encoding: a fixed prefix and the 65-byte uncompressed P-256 point.",
    SignPub,
    91
);

public_debug!(SignPub);

fixed_bytes!(
    "The 32 random bytes the server answers a sign-in with, which the device signs.",
    ChallengeNonce,
    32
);

public_debug!(ChallengeNonce);

fixed_bytes!(
    "An ECDSA P-256 signature with SHA-256, as `r ‖ s`.",
    SessionSignature,
    64
);

public_debug!(SessionSignature);

bounded_bytes!(
    "A device's name sealed under the device subkey, as the server keeps it: 1 to 256 bytes.",
    DeviceLabel,
    1,
    256
);

/// The key pair a device makes once and keeps on itself.
#[derive(Clone)]
pub struct DeviceKey(SigningKey);

impl std::fmt::Debug for DeviceKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "DeviceKey({})", self.device_id().to_text())
    }
}

/// A device's public key, checked to be a point on P-256.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DevicePublicKey(VerifyingKey);

impl DeviceKey {
    /// The key whose private scalar is `scalar`, big-endian, or `None` when it is 0 or not below the curve's order.
    /// The device makes the scalar from 32 random bytes, and tries again on `None`.
    #[must_use]
    pub fn from_scalar(scalar: [u8; 32]) -> Option<Self> {
        SigningKey::from_bytes(&scalar.into()).ok().map(Self)
    }

    /// The public key in its SPKI encoding.
    #[must_use]
    pub fn sign_pub(&self) -> SignPub {
        let point = self.0.verifying_key().to_sec1_point(false);
        let mut bytes = [0; 91];
        bytes[..SPKI_PREFIX.len()].copy_from_slice(&SPKI_PREFIX);
        bytes[SPKI_PREFIX.len()..].copy_from_slice(point.as_bytes());
        SignPub(bytes)
    }

    /// The device's id, the SHA-256 of its public key's SPKI encoding.
    #[must_use]
    pub fn device_id(&self) -> DeviceId {
        self.sign_pub().device_id()
    }

    /// The device's label: an empty name, sealed under the library's device subkey with `nonce` and bound to the
    /// device id.
    ///
    /// # Panics
    ///
    /// Never: an empty name sealed is 29 bytes, within a label's 1 to 256.
    #[must_use]
    pub fn label(&self, device_subkey: &Subkey, nonce: [u8; 12]) -> DeviceLabel {
        let sealed = device_subkey.seal(nonce, &[], self.device_id().to_text().as_bytes());
        DeviceLabel::new(sealed).expect("an empty name sealed is 29 bytes")
    }

    /// `message` signed with ECDSA P-256 and SHA-256, with the nonce of RFC 6979, so no randomness is needed.
    #[must_use]
    pub fn sign(&self, message: &[u8]) -> SessionSignature {
        let signature: Signature = self.0.sign(message);
        SessionSignature(signature.to_bytes().into())
    }
}

impl SignPub {
    /// The id of the device that holds this key: its SHA-256.
    #[must_use]
    pub fn device_id(&self) -> DeviceId {
        DeviceId::new(sha256(&self.0))
    }

    /// The public key, or `None` unless the bytes are the SPKI encoding of an uncompressed point on P-256.
    #[must_use]
    pub fn public_key(&self) -> Option<DevicePublicKey> {
        let (prefix, point) = self.0.split_at(SPKI_PREFIX.len());
        if prefix != SPKI_PREFIX || point[0] != 4 {
            return None;
        }
        VerifyingKey::from_sec1_bytes(point)
            .ok()
            .map(DevicePublicKey)
    }
}

impl DevicePublicKey {
    /// Whether `signature` is this key's signature of `message`.
    #[must_use]
    pub fn verifies(&self, message: &[u8], signature: &SessionSignature) -> bool {
        Signature::from_slice(&signature.0)
            .is_ok_and(|signature| self.0.verify(message, &signature).is_ok())
    }
}

/// The message a device signs to sign in: `notebook/auth/v1`, the library id's 22 characters and the nonce, 70
/// bytes.
#[must_use]
pub fn auth_message(library: LibraryId, nonce: &ChallengeNonce) -> Vec<u8> {
    [
        SIGNED_MESSAGE_CONTEXT,
        library.to_text().as_bytes(),
        &nonce.0,
    ]
    .concat()
}

/// A device as it introduces itself to a library.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DeviceRegistration {
    /// The device's id.
    #[serde(rename = "deviceID")]
    pub device_id: DeviceId,
    /// Its label.
    pub label: DeviceLabel,
    /// Its public key.
    pub sign_pub: SignPub,
}

/// Why the server refuses a registration.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RegistrationProblem {
    /// The public key is not the SPKI encoding of a point on P-256.
    NotP256,
    /// The device id is not the SHA-256 of the public key.
    DeviceIdIsNotTheHash,
}

impl RegistrationProblem {
    /// The server's message for the problem.
    #[must_use]
    pub const fn message(self) -> &'static str {
        match self {
            Self::NotP256 => "signPub is not a P-256 public key",
            Self::DeviceIdIsNotTheHash => "deviceID is not the SHA-256 of signPub",
        }
    }
}

impl DeviceRegistration {
    /// What is wrong with the registration, in the order the server checks it, or `None` when it is sound.
    #[must_use]
    pub fn problem(&self) -> Option<RegistrationProblem> {
        if self.sign_pub.public_key().is_none() {
            return Some(RegistrationProblem::NotP256);
        }
        (self.sign_pub.device_id() != self.device_id)
            .then_some(RegistrationProblem::DeviceIdIsNotTheHash)
    }
}
