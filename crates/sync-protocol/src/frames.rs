use serde::{Deserialize, Serialize};

use crate::identifiers::{DeviceId, SessionToken};
use crate::json::NoFields;
use crate::records::Cursor;

/// What the device sends first on the socket.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum ClientFrame {
    /// The session that the socket belongs to.
    Hello {
        /// The session's token.
        token: SessionToken,
    },
}

/// What the server says on the socket.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", from = "ServerFrameText")]
pub enum ServerFrame {
    /// The hello was taken.
    Ready {
        /// The device signed in.
        #[serde(rename = "deviceID")]
        device_id: DeviceId,
    },
    /// Another device wrote, up to this cursor.
    ChangesAvailable {
        /// The cursor after the write.
        cursor: Cursor,
    },
    /// The library was deleted.
    LibraryDeleted,
    /// The session is not good.
    Unauthorized,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
enum ServerFrameText {
    Ready {
        #[serde(rename = "deviceID")]
        device_id: DeviceId,
    },
    ChangesAvailable {
        cursor: Cursor,
    },
    LibraryDeleted(NoFields),
    Unauthorized(NoFields),
}

impl From<ServerFrameText> for ServerFrame {
    fn from(text: ServerFrameText) -> Self {
        match text {
            ServerFrameText::Ready { device_id } => Self::Ready { device_id },
            ServerFrameText::ChangesAvailable { cursor } => Self::ChangesAvailable { cursor },
            ServerFrameText::LibraryDeleted(NoFields) => Self::LibraryDeleted,
            ServerFrameText::Unauthorized(NoFields) => Self::Unauthorized,
        }
    }
}

/// The frame the device sends to keep a quiet socket open, which the server answers without waking.
pub const PING_FRAME: &str = r#"{"type":"ping"}"#;

/// The server's answer to a ping.
pub const PONG_FRAME: &str = r#"{"type":"pong"}"#;

/// The code the server closes a socket with when its session is not good.
pub const UNAUTHORIZED_CLOSE_CODE: u16 = 4401;

/// The code the server closes a socket with when its library is deleted.
pub const LIBRARY_DELETED_CLOSE_CODE: u16 = 4404;
