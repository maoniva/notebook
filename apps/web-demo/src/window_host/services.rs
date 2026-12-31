use host_contract::{App, HostEventKind, HostTime};

use super::WindowHost;
use host_shared::{PlatformClipboard, PlatformKeyStore, PlatformServices, service_result};

impl<A: App> WindowHost<A> {
    /// Answers the app's clipboard requests from `clipboard` from now on, in place of answering them unavailable.
    pub fn use_clipboard(&mut self, clipboard: Box<dyn PlatformClipboard>) {
        self.clipboard = Some(clipboard);
    }

    /// Answers the app's key store requests from `key_store` from now on, in place of answering them unavailable.
    pub fn use_key_store(&mut self, key_store: Box<dyn PlatformKeyStore>) {
        self.key_store = Some(key_store);
    }

    pub(super) fn answer_services(&mut self, now: HostTime) {
        for (id, service) in std::mem::take(&mut self.services_to_answer) {
            let services = PlatformServices {
                clipboard: self.clipboard.as_deref_mut(),
                key_store: self.key_store.as_deref_mut(),
                segmented_controls: None,
            };
            let result = service_result(services, service);
            self.deliver(now, HostEventKind::ServiceReply { id, result });
        }
    }
}
