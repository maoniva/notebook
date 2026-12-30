use host_contract::App;
use host_shared::{PlatformKeyStore, PlatformServices, service_result};

use super::TestHost;
use crate::TestKeyStore;

impl<A: App> TestHost<A> {
    /// Answers the app's key store requests from `key_store` when [`Self::answer_key_store_requests`] is called, in
    /// place of answering them unavailable.
    pub fn use_key_store(&mut self, key_store: TestKeyStore) {
        self.key_store = Some(key_store);
    }

    /// The key store given to [`Self::use_key_store`], if any.
    pub const fn key_store_mut(&mut self) -> Option<&mut TestKeyStore> {
        self.key_store.as_mut()
    }

    /// Takes back the key store given to [`Self::use_key_store`], as a test does to hand it to the host of a relaunch.
    pub const fn take_key_store(&mut self) -> Option<TestKeyStore> {
        self.key_store.take()
    }

    /// Answers every key store request the app made that has no reply yet, oldest first, each reply an event of its
    /// own: from the key store given to [`Self::use_key_store`], or unavailable when there is none. A request the app
    /// makes on taking a reply waits for the next call.
    pub fn answer_key_store_requests(&mut self) {
        for (id, service) in std::mem::take(&mut self.key_store_requests) {
            if !self.unanswered_request_ids.contains(&id) {
                continue;
            }
            let services = PlatformServices {
                clipboard: None,
                key_store: self
                    .key_store
                    .as_mut()
                    .map(|key_store| key_store as &mut dyn PlatformKeyStore),
                segmented_controls: None,
            };
            let result = service_result(services, service);
            self.answer_service(id, result);
        }
    }
}
