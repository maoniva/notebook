use sync_protocol::{LibraryKey, SealingRoot, SignedIn, Subkey, Writer};

/// What a device needs to sync with its library: its session, the key its payloads are sealed under, and the name
/// it writes records as.
#[derive(Clone, Debug)]
pub struct SyncAccess {
    /// The library and the session's token.
    pub signed: SignedIn,
    /// The subkey records' payloads are sealed under.
    pub payload_key: Subkey,
    /// Which device writes, as the server is told.
    pub writer: Writer,
}

impl SyncAccess {
    /// The access of a device signed in as `signed` to a library whose key is `key`, writing as `writer`.
    #[must_use]
    pub fn new(signed: SignedIn, key: &LibraryKey, writer: Writer) -> Self {
        Self {
            signed,
            payload_key: SealingRoot::derive(key, signed.library).payload_subkey(),
            writer,
        }
    }
}
