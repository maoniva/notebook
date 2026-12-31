use std::collections::BTreeMap;
use std::collections::btree_map::Entry;
use std::sync::{Arc, Mutex, PoisonError};

use host_contract::{
    Secret, SecretBytes, SecretStore, ServiceFailure, ServiceRequest, ServiceResult,
};
use host_shared::{PlatformKeyStore, PlatformServices, SecretWrite, service_result};

type Items = BTreeMap<(String, String), SecretBytes>;

/// A key store in memory, which a test gives a [`TestHost`](crate::TestHost) to answer the app's key store requests.
///
/// Items of a shared store reach every key store made from this one by [`Self::another_device`], as iCloud Keychain
/// carries them to the person's other devices; items of a store that is not shared stay in this one.
#[derive(Debug, Default)]
pub struct TestKeyStore {
    shared_items: Arc<Mutex<Items>>,
    device_items: Items,
}

impl TestKeyStore {
    /// The key store of another device of the same person: it holds every shared item of this one, now and later,
    /// and none of its other items.
    #[must_use]
    pub fn another_device(&self) -> Self {
        Self {
            shared_items: Arc::clone(&self.shared_items),
            device_items: Items::new(),
        }
    }

    /// Answers a key store request as the test host does, for a test that runs an engine with no app.
    pub fn answer(&mut self, request: ServiceRequest) -> ServiceResult {
        service_result(
            PlatformServices {
                clipboard: None,
                key_store: Some(self),
                segmented_controls: None,
            },
            request,
        )
    }

    /// Every shared item of `service`, by account, as a test checks which library keys are left.
    #[must_use]
    pub fn shared_accounts(&self, service: &str) -> Vec<String> {
        lock(&self.shared_items)
            .keys()
            .filter(|(held, _)| held == service)
            .map(|(_, account)| account.clone())
            .collect()
    }

    /// Makes this key store share its shared items with `other`'s from now on, as when the person signs both
    /// devices in to one account: every shared item of this one moves into `other`'s, never over one it holds.
    pub fn share_items_with(&mut self, other: &Self) {
        if Arc::ptr_eq(&self.shared_items, &other.shared_items) {
            return;
        }
        let own = std::mem::take(&mut *lock(&self.shared_items));
        let mut theirs = lock(&other.shared_items);
        for (key, bytes) in own {
            theirs.entry(key).or_insert(bytes);
        }
        drop(theirs);
        self.shared_items = Arc::clone(&other.shared_items);
    }

    fn with_items<T>(&mut self, store: &SecretStore, change: impl FnOnce(&mut Items) -> T) -> T {
        if store.shared {
            change(&mut lock(&self.shared_items))
        } else {
            change(&mut self.device_items)
        }
    }
}

fn lock(items: &Mutex<Items>) -> std::sync::MutexGuard<'_, Items> {
    items.lock().unwrap_or_else(PoisonError::into_inner)
}

impl PlatformKeyStore for TestKeyStore {
    fn read_all(&mut self, store: &SecretStore) -> Result<Vec<Secret>, ServiceFailure> {
        Ok(self.with_items(store, |items| {
            items
                .iter()
                .filter(|((service, _), _)| *service == store.service)
                .map(|((_, account), bytes)| Secret {
                    account: account.clone(),
                    bytes: bytes.clone(),
                })
                .collect()
        }))
    }

    fn write_new(
        &mut self,
        store: &SecretStore,
        account: &str,
        bytes: &SecretBytes,
    ) -> Result<SecretWrite, ServiceFailure> {
        let key = (store.service.clone(), account.to_owned());
        Ok(self.with_items(store, |items| match items.entry(key) {
            Entry::Occupied(held) => SecretWrite::AlreadyThere(held.get().clone()),
            Entry::Vacant(place) => {
                place.insert(bytes.clone());
                SecretWrite::Written
            }
        }))
    }

    fn delete(&mut self, store: &SecretStore, account: &str) -> Result<(), ServiceFailure> {
        let key = (store.service.clone(), account.to_owned());
        self.with_items(store, |items| items.remove(&key));
        Ok(())
    }
}
