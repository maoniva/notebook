//! The sync server's protocol as plain data: routes, request and reply bodies, base64url, cursors and results. And
//! the client's cryptography: the derived keys, the envelope, the admission proofs, the device key, its id and the
//! message it signs. Nonces, keys and times are passed in; nothing here reads a clock, makes a random number or does
//! input or output.

mod base64url;
mod byte_fields;
mod device;
mod envelope;
mod identifiers;
mod keys;
mod numbers;

pub use base64url::{decode_base64url, encode_base64url};
pub use device::{
    ChallengeNonce, DeviceKey, DeviceLabel, DevicePublicKey, DeviceRegistration, RegistrationProblem,
    SessionSignature, SignPub, auth_message,
};
pub use envelope::{ENVELOPE_OVERHEAD, Subkey};
pub use identifiers::{DeviceId, LibraryId, NotAllowed, RecordKind, RecordName, RefusalMessage, SessionToken, Writer};
pub use keys::{AdmissionProof, AdmissionVerifier, LibraryKey, SealingRoot, sha256};
pub use numbers::{
    AdmissionCounter, CHALLENGE_LIFETIME, Generation, LARGEST_EXACT_NUMBER, Lifetime, OutOfRange, RetryAfter,
    SESSION_LIFETIME, Sequence, Timestamp, Version,
};
