//! The sync server's protocol as plain data: routes, request and reply bodies, base64url, cursors and results. And
//! the client's cryptography: the derived keys, the envelope, the admission proofs, the device key, its id and the
//! message it signs. Nonces, keys and times are passed in; nothing here reads a clock, makes a random number or does
//! input or output.

mod account;
mod base64url;
mod byte_fields;
mod device;
mod envelope;
mod frames;
mod identifiers;
mod json;
mod keys;
mod limits;
mod numbers;
mod records;
mod refusals;
mod routes;
mod server;

pub use account::{
    AdmissionCounterReply, AdmissionRequest, ChallengeReply, ChallengeRequest, ClaimRequest,
    LibraryReply, OkReply, PrepareReply, SessionReply, SessionRequest, Yes,
};
pub use base64url::{decode_base64url, encode_base64url};
pub use device::{
    ChallengeNonce, DeviceKey, DeviceLabel, DevicePublicKey, DeviceRegistration,
    RegistrationProblem, SessionSignature, SignPub, auth_message,
};
pub use envelope::{ENVELOPE_OVERHEAD, Subkey};
pub use frames::{
    ClientFrame, LIBRARY_DELETED_CLOSE_CODE, PING_FRAME, PONG_FRAME, ServerFrame,
    UNAUTHORIZED_CLOSE_CODE,
};
pub use identifiers::{
    DeviceId, LibraryId, NotAllowed, RecordKind, RecordName, RefusalMessage, SessionToken, Writer,
};
pub use json::{ProtocolError, parse_json, to_json};
pub use keys::{AdmissionProof, AdmissionVerifier, LibraryKey, SealingRoot, sha256};
pub use limits::{
    CLIENT_PUSH_PAYLOAD_BYTES, FETCH_NAMES, PAYLOAD_BYTES, PULL_PAGE_BYTES, PULL_PAGE_RECORDS,
    PUSH_BODY_BYTES, PUSH_RECORDS, REQUEST_BODY_BYTES, SERVER_PUSH_PAYLOAD_BYTES,
};
pub use numbers::{
    AdmissionCounter, CHALLENGE_LIFETIME, Generation, LARGEST_EXACT_NUMBER, Lifetime, OutOfRange,
    RetryAfter, SESSION_LIFETIME, Sequence, Timestamp, Version,
};
pub use records::{
    BatchProblem, Cursor, FetchProblem, FetchReply, FetchRequest, FetchResult, PullReply,
    PullRequest, PushReply, PushRequest, PushResult, RecordDeletion, RecordPayload, RecordSave,
    SealedParent, ServerRecord,
};
pub use refusals::ErrorReply;
pub use routes::{Endpoint, LibraryAction, Method, Route};
pub use server::{ServerAnswer, ServerFailure, SignedIn, SocketEvent, SocketId, SyncServer};
