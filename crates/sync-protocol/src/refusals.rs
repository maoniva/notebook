use serde::{Deserialize, Serialize};

use crate::identifiers::RefusalMessage;
use crate::numbers::{Generation, RetryAfter};

/// The body of a refused request, with what the device needs to act on it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "error", rename_all = "camelCase", deny_unknown_fields)]
pub enum ErrorReply {
    /// The body broke a rule of the protocol.
    BadRequest {
        /// What was wrong.
        message: RefusalMessage,
    },
    /// No session, an expired one, or a challenge that does not hold.
    Unauthorized,
    /// The device is not one of the library's devices.
    NotLinked,
    /// The device was removed from the library.
    DeviceRevoked,
    /// The library or the record does not exist, or an admission proof is wrong.
    NotFound,
    /// The request is of another generation.
    GenerationMismatch {
        /// The library's generation.
        generation: Generation,
    },
    /// The library was claimed already.
    LibraryExists,
    /// The cursor is older than the deletions the server still keeps.
    CursorExpired,
    /// The body is larger than the server reads.
    TooLarge,
    /// Too many requests: ask again later.
    Retry {
        /// How many seconds to wait.
        #[serde(rename = "retryAfter")]
        retry_after: RetryAfter,
    },
    /// The server failed.
    Internal,
    /// The library holds as much as it may.
    QuotaExceeded,
}

impl ErrorReply {
    /// The HTTP status the server answers it with.
    #[must_use]
    pub const fn http_status(&self) -> u16 {
        match self {
            Self::BadRequest { .. } => 400,
            Self::Unauthorized | Self::NotLinked | Self::DeviceRevoked => 401,
            Self::NotFound => 404,
            Self::GenerationMismatch { .. } | Self::LibraryExists => 409,
            Self::CursorExpired => 410,
            Self::TooLarge => 413,
            Self::Retry { .. } => 429,
            Self::Internal => 500,
            Self::QuotaExceeded => 507,
        }
    }
}
