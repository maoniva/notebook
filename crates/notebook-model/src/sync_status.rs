/// What the sync status says, as the foot of the notes sidebar shows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SyncStatus {
    /// Every change on this device is sent, and every change on the server is here.
    UpToDate,
    /// A round is under way, or the device is joining a library.
    Syncing,
    /// The server cannot be reached; changes wait.
    Offline,
    /// The server refuses, is over a limit, or fails; changes wait.
    Unavailable,
    /// Some records could not be read.
    SomeUnreadable,
    /// Some records are of a newer format than this app reads.
    NewerFormat,
}
