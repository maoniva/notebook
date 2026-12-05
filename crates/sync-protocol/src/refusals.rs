use serde::{Deserialize, Serialize};

use crate::identifiers::RefusalMessage;
use crate::json::NoFields;
use crate::numbers::{Generation, RetryAfter};

/// The body of a refused request, with what the device needs to act on it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "error", rename_all = "camelCase", from = "ErrorReplyText")]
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
            Self::Unauthorized | Self::NotLinked => 401,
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

#[derive(Deserialize)]
#[serde(tag = "error", rename_all = "camelCase", deny_unknown_fields)]
enum ErrorReplyText {
    BadRequest {
        message: RefusalMessage,
    },
    Unauthorized(NoFields),
    NotLinked(NoFields),
    NotFound(NoFields),
    GenerationMismatch {
        generation: Generation,
    },
    LibraryExists(NoFields),
    CursorExpired(NoFields),
    TooLarge(NoFields),
    Retry {
        #[serde(rename = "retryAfter")]
        retry_after: RetryAfter,
    },
    Internal(NoFields),
    QuotaExceeded(NoFields),
}

impl From<ErrorReplyText> for ErrorReply {
    fn from(text: ErrorReplyText) -> Self {
        match text {
            ErrorReplyText::BadRequest { message } => Self::BadRequest { message },
            ErrorReplyText::Unauthorized(NoFields) => Self::Unauthorized,
            ErrorReplyText::NotLinked(NoFields) => Self::NotLinked,
            ErrorReplyText::NotFound(NoFields) => Self::NotFound,
            ErrorReplyText::GenerationMismatch { generation } => {
                Self::GenerationMismatch { generation }
            }
            ErrorReplyText::LibraryExists(NoFields) => Self::LibraryExists,
            ErrorReplyText::CursorExpired(NoFields) => Self::CursorExpired,
            ErrorReplyText::TooLarge(NoFields) => Self::TooLarge,
            ErrorReplyText::Retry { retry_after } => Self::Retry { retry_after },
            ErrorReplyText::Internal(NoFields) => Self::Internal,
            ErrorReplyText::QuotaExceeded(NoFields) => Self::QuotaExceeded,
        }
    }
}
