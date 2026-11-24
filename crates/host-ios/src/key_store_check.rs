use host_contract::SecretStore;
use host_shared::KeyStoreCheck;

use super::NotIos;

/// Writes a throwaway key through the iOS key store, reads it back and deletes it, with
/// [`host_shared::check_key_store`] in `store`, which the program names, such as its test library keys.
///
/// # Errors
///
/// Returns [`NotIos`] at once on any other platform.
#[cfg(target_os = "ios")]
pub fn check_key_store(store: &SecretStore) -> Result<KeyStoreCheck, NotIos> {
    Ok(host_shared::check_key_store(
        &mut host_apple::SyncedKeychain,
        store,
    ))
}

/// Writes a throwaway key through the iOS key store, reads it back and deletes it, with
/// [`host_shared::check_key_store`] in `store`, which the program names, such as its test library keys.
///
/// # Errors
///
/// Returns [`NotIos`] at once on any other platform.
#[cfg(not(target_os = "ios"))]
pub const fn check_key_store(_store: &SecretStore) -> Result<KeyStoreCheck, NotIos> {
    Err(NotIos)
}
