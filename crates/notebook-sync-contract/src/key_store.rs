use std::fmt;

/// Which of the host's key stores a request names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyStore {
    /// The library keys, one item for each library, which the person's devices share.
    LibraryKeys,
    /// This device's own key, which stays on the device.
    DeviceKey,
}

/// A secret's bytes, which print as their count alone.
#[derive(Clone, PartialEq, Eq)]
pub struct SecretBytes(pub Vec<u8>);

impl fmt::Debug for SecretBytes {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "SecretBytes({} bytes)", self.0.len())
    }
}

/// What the engine asks of the host's key store, through the app.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum KeyStoreRequest {
    /// Read every item of the store.
    ReadEvery(KeyStore),
    /// Write one item, by its account.
    Write {
        /// The store.
        store: KeyStore,
        /// The item's account.
        account: String,
        /// The item's value.
        value: SecretBytes,
    },
    /// Delete one item, by its account.
    Delete {
        /// The store.
        store: KeyStore,
        /// The item's account.
        account: String,
    },
}

/// What the host's key store answered, passed back by the app.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum KeyStoreAnswer {
    /// Every item of the store, each its account and value.
    Read(Vec<(String, SecretBytes)>),
    /// The item is written.
    Written,
    /// The store held the item's account already, with this value, and kept it.
    AlreadyThere(SecretBytes),
    /// The item is deleted, or was not there.
    Deleted,
    /// This host keeps no secrets.
    Unavailable,
    /// The key store failed, with its reason.
    Failed(String),
}
