use host_shared::KeyStoreCheck;

use super::NotIos;

/// Writes a throwaway key through the iOS key store, reads it back and deletes it, with
/// [`host_shared::check_key_store`] in the store [`host_shared::KEY_STORE_CHECK_SERVICE`], shared as a library key is.
///
/// # Errors
///
/// Returns [`NotIos`] at once on any other platform.
pub fn check_key_store() -> Result<KeyStoreCheck, NotIos> {
    let store = host_shared::key_store_check_store();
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
