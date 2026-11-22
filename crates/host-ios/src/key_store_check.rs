use host_contract::SecretStore;
use host_shared::KeyStoreCheck;

use super::NotIos;

/// The service of the store the check writes its throwaway key in: the test library keys, which no library uses.
///
/// So the check never touches the owner's real library key. Its items sync through iCloud Keychain as library keys do.
pub const KEY_STORE_CHECK_SERVICE: &str = "com.avinoam.notebook-rust.test-library-key";

/// Writes a throwaway key through the iOS key store, reads it back and deletes it, with
/// [`host_shared::check_key_store`] in the store [`KEY_STORE_CHECK_SERVICE`], shared as a library key is.
///
/// # Errors
///
/// Returns [`NotIos`] at once on any other platform.
pub fn check_key_store() -> Result<KeyStoreCheck, NotIos> {
    let store = SecretStore {
        service: KEY_STORE_CHECK_SERVICE.to_owned(),
        shared: true,
    };
    #[cfg(target_os = "ios")]
    {
        Ok(host_shared::check_key_store(
            &mut host_apple::SyncedKeychain,
            &store,
        ))
    }
    #[cfg(not(target_os = "ios"))]
    {
        let _ = store;
        Err(NotIos)
    }
}
