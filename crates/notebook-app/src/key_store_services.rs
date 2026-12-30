use host_contract::{SecretStore, ServiceFailure, ServiceRequest, ServiceResult};
use notebook_sync_contract::{KeyStore, KeyStoreAnswer, KeyStoreRequest, SecretBytes};

use crate::APP_IDENTIFIER;

/// The host's names for the key stores the sync engine asks for: the library keys, which reach the person's other
/// devices, and the device key, which stays on this one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyStoreServices {
    /// The service of the library keys.
    pub library_keys: String,
    /// The service of the device key.
    pub device_key: String,
}

impl KeyStoreServices {
    /// The app's own names, `com.maoniva.notebook.library-key` and `com.maoniva.notebook.device-key`.
    #[must_use]
    pub fn of_the_app() -> Self {
        Self {
            library_keys: format!("{APP_IDENTIFIER}.library-key"),
            device_key: format!("{APP_IDENTIFIER}.device-key"),
        }
    }

    /// The names every test passes, `com.maoniva.notebook.test-library-key` and `…test-device-key`, so that no
    /// test reaches the owner's real library key.
    #[must_use]
    pub fn of_tests() -> Self {
        Self {
            library_keys: format!("{APP_IDENTIFIER}.test-library-key"),
            device_key: format!("{APP_IDENTIFIER}.test-device-key"),
        }
    }

    /// The names a program syncs through: the tests' with a developer's server address, so that a developer's run
    /// never reaches the person's real library key, and the app's own otherwise.
    #[must_use]
    pub fn for_program(address_is_a_developers: bool) -> Self {
        if address_is_a_developers {
            Self::of_tests()
        } else {
            Self::of_the_app()
        }
    }

    /// The store of the library keys, which reach the person's other devices.
    #[must_use]
    pub fn library_keys_store(&self) -> SecretStore {
        self.store(KeyStore::LibraryKeys)
    }

    fn store(&self, store: KeyStore) -> SecretStore {
        match store {
            KeyStore::LibraryKeys => SecretStore {
                service: self.library_keys.clone(),
                shared: true,
            },
            KeyStore::DeviceKey => SecretStore {
                service: self.device_key.clone(),
                shared: false,
            },
        }
    }

    /// The host service that answers `request`.
    #[must_use]
    pub fn service_request(&self, request: KeyStoreRequest) -> ServiceRequest {
        match request {
            KeyStoreRequest::ReadEvery(store) => ServiceRequest::ReadSecrets {
                store: self.store(store),
            },
            KeyStoreRequest::Write {
                store,
                account,
                value,
            } => ServiceRequest::WriteSecret {
                store: self.store(store),
                account,
                bytes: host_contract::SecretBytes(value.0),
            },
            KeyStoreRequest::Delete { store, account } => ServiceRequest::DeleteSecret {
                store: self.store(store),
                account,
            },
        }
    }
}

impl Default for KeyStoreServices {
    fn default() -> Self {
        Self::of_the_app()
    }
}

/// The host's reply to a key store request, as the sync engine is told it.
#[must_use]
pub fn key_store_answer(result: ServiceResult) -> KeyStoreAnswer {
    match result {
        ServiceResult::SecretsRead(secrets) => KeyStoreAnswer::Read(
            secrets
                .into_iter()
                .map(|secret| (secret.account, SecretBytes(secret.bytes.0)))
                .collect(),
        ),
        ServiceResult::SecretWritten => KeyStoreAnswer::Written,
        ServiceResult::SecretAlreadyThere(bytes) => {
            KeyStoreAnswer::AlreadyThere(SecretBytes(bytes.0))
        }
        ServiceResult::SecretDeleted => KeyStoreAnswer::Deleted,
        ServiceResult::Failed(ServiceFailure::Unavailable) => KeyStoreAnswer::Unavailable,
        ServiceResult::Failed(failure) => KeyStoreAnswer::Failed(format!("{failure:?}")),
        ServiceResult::ClipboardWritten
        | ServiceResult::ClipboardRead(_)
        | ServiceResult::HapticPlayed
        | ServiceResult::ClipboardChecked(_)
        | ServiceResult::MisspelledWordsFound(_)
        | ServiceResult::SpellingsSuggested(_)
        | ServiceResult::TypedReplaced(_)
        | ServiceResult::SpellingLearned
        | ServiceResult::MenuClosed { .. }
        | ServiceResult::AlertAnswered(_)
        | ServiceResult::DayPicked(_)
        | ServiceResult::SegmentedControlMeasured(_) => {
            KeyStoreAnswer::Failed("the host answered with another service's reply".to_owned())
        }
    }
}
