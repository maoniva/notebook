use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::device::{ChallengeNonce, DeviceRegistration, SessionSignature};
use crate::identifiers::{DeviceId, LibraryId, SessionToken};
use crate::keys::{AdmissionProof, AdmissionVerifier};
use crate::numbers::{AdmissionCounter, Generation, Timestamp};

/// The first device's claim of a new library, with the verifier of the first admission proof.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClaimRequest {
    /// The device that starts the library.
    pub device: DeviceRegistration,
    /// The SHA-256 of admission proof 0.
    pub verifier: AdmissionVerifier,
}

/// A library and its generation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LibraryReply {
    /// The library.
    #[serde(rename = "libraryID")]
    pub library: LibraryId,
    /// Its generation.
    pub generation: Generation,
}

/// A device asking for a challenge to sign.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChallengeRequest {
    /// The device.
    #[serde(rename = "deviceID")]
    pub device_id: DeviceId,
}

/// A challenge, single use, and when it expires.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChallengeReply {
    /// The bytes to sign, after the context and the library id.
    pub nonce: ChallengeNonce,
    /// When the challenge expires.
    pub expires_at: Timestamp,
}

/// A device's signature of a challenge, to sign in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SessionRequest {
    /// The device.
    #[serde(rename = "deviceID")]
    pub device_id: DeviceId,
    /// The challenge it signed.
    pub nonce: ChallengeNonce,
    /// Its signature of the signed message.
    pub signature: SessionSignature,
}

/// A session's token and when it expires.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionReply {
    /// The token that signs requests in.
    pub token: SessionToken,
    /// When it expires.
    pub expires_at: Timestamp,
}

/// What a signed-in device learns before a round: the library, its generation and the device.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PrepareReply {
    /// The library.
    #[serde(rename = "libraryID")]
    pub library: LibraryId,
    /// Its generation.
    pub generation: Generation,
    /// The device signed in.
    #[serde(rename = "deviceID")]
    pub device_id: DeviceId,
}

/// The count of admissions so far, which names the next proof.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AdmissionCounterReply {
    /// The count.
    pub counter: AdmissionCounter,
}

/// A device admitting itself by the next proof, with the verifier of the proof after it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AdmissionRequest {
    /// The device to admit.
    pub device: DeviceRegistration,
    /// The proof the counter names.
    pub proof: AdmissionProof,
    /// The SHA-256 of the proof after it.
    pub next_verifier: AdmissionVerifier,
}

/// The answer to a request that has nothing to say but yes, such as deleting a library.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OkReply {
    /// Always yes.
    pub ok: Yes,
}

/// `true`, the only value a field of a plain yes takes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Yes;

impl Serialize for Yes {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_bool(true)
    }
}

impl<'de> Deserialize<'de> for Yes {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        if bool::deserialize(deserializer)? {
            Ok(Self)
        } else {
            Err(serde::de::Error::custom("must be true"))
        }
    }
}
