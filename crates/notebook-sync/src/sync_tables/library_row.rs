use sync_protocol::{DeviceId, Generation, LibraryId, SessionToken, Timestamp};

/// The row of `sync_library`: which library the file syncs with, as which device, its session, and a younger library
/// it left and has not finished leaving.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SyncLibraryRow {
    /// The library the file belongs to, or `None` before the device has one.
    pub library: Option<LibraryId>,
    /// The device the file last synced as.
    pub device: Option<DeviceId>,
    /// The session kept from the last sign-in.
    pub session: Option<StoredSession>,
    /// A younger library the device left while joining the oldest, until the server deleted it and its key is gone.
    pub left_library: Option<LibraryId>,
}

/// A session's token and when it expires, as the file keeps it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StoredSession {
    /// The token.
    pub token: SessionToken,
    /// When it expires.
    pub expires: Timestamp,
}

/// The library a file is pointed at when its device joins one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct JoinedLibrary {
    /// The library.
    pub library: LibraryId,
    /// The device that joined it.
    pub device: DeviceId,
    /// The library's generation.
    pub generation: Generation,
    /// The session the device signed in with.
    pub session: StoredSession,
    /// The younger library the device leaves, if it was on one.
    pub left_library: Option<LibraryId>,
}
