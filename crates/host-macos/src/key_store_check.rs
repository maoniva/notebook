use std::path::Path;

use host_contract::SecretStore;
use host_shared::KeyStoreCheck;

/// Writes a throwaway key through the key store the macOS host uses, reads it back and deletes it.
///
/// It runs [`host_shared::check_key_store`] in `store`, which the program names, such as its test library keys. The key store is the keychain iCloud Keychain syncs when the app is signed for it, and otherwise
/// none, whose answers are all unavailable, as [`crate::macos_abilities`] says. The data folder is taken as the Linux
/// host's check takes it, and holds no secret on macOS. On another platform every answer is unavailable.
#[must_use]
pub fn check_key_store(data_folder: Option<&Path>, store: &SecretStore) -> KeyStoreCheck {
    let _ = data_folder;
    #[cfg(target_os = "macos")]
    if host_apple::signed_for_keychain() {
        return host_shared::check_key_store(&mut host_apple::SyncedKeychain, store);
    }
    host_shared::check_key_store(&mut host_shared::UnavailableKeyStore, store)
}
