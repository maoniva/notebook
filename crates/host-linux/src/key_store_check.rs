use std::path::Path;

use host_shared::{KeyStoreCheck, UnavailableKeyStore, key_store_check_store};

use super::file_key_store::FileKeyStore;

/// Writes a throwaway key through the key store the Linux host keeps in `data_folder`, reads it back and deletes it.
///
/// It runs [`host_shared::check_key_store`] in the store [`host_shared::KEY_STORE_CHECK_SERVICE`]. With no data
/// folder every answer is unavailable, as the host's are, and the check fails.
#[must_use]
pub fn check_key_store(data_folder: Option<&Path>) -> KeyStoreCheck {
    let store = key_store_check_store();
    data_folder.map_or_else(
        || host_shared::check_key_store(&mut UnavailableKeyStore, &store),
        |data_folder| {
            let mut key_store = FileKeyStore::in_data_folder(data_folder.to_path_buf());
            host_shared::check_key_store(&mut key_store, &store)
        },
    )
}
