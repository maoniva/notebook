use notebook_store::{ContentId, RemoteChange};

use crate::key_store::{KeyStoreAnswer, KeyStoreRequest};

/// The number an engine gives each remote change it sends, which the app's answer carries back.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RemoteChangeNumber(pub u64);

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

/// A message from the app to the engine.
#[derive(Debug, PartialEq, Eq)]
pub enum ToEngine {
    /// The app came to the front, or opened.
    Foreground,
    /// The app left the screen.
    Background,
    /// The app is closing, or syncs nothing on this host; the engine sends nothing after it.
    Close,
    /// A save was answered, so the change queue may hold more.
    Saved,
    /// The app took in the remote change of that number: storage refused the items `refused` and wrote the rest.
    ChangeApplied {
        /// The remote change.
        change: RemoteChangeNumber,
        /// The items storage refused.
        refused: Vec<ContentId>,
    },
    /// The host answered the key store request the engine asked for.
    KeyStoreAnswered(KeyStoreAnswer),
}

/// A message from the engine to the app.
#[derive(Debug)]
pub enum ToApp {
    /// The sync status to show; the newest is the one shown.
    Status(SyncStatus),
    /// Content from another device, to take in.
    RemoteChange {
        /// The number the app's answer carries back.
        change: RemoteChangeNumber,
        /// The change.
        remote_change: RemoteChange,
    },
    /// A request for the host's key store, which the app sends and answers once, in the order asked.
    AskKeyStore(KeyStoreRequest),
}
