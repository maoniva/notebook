use host_contract::{App, HostEventKind, HostTime};

use super::WindowHost;
use crate::platform_clipboard::{PlatformClipboard, service_result};

impl<A: App> WindowHost<A> {
    /// Answers the app's clipboard requests from `clipboard` from now on, in place of answering them unavailable.
    /// Every other service stays unavailable.
    pub fn use_clipboard(&mut self, clipboard: Box<dyn PlatformClipboard>) {
        self.clipboard = Some(clipboard);
    }

    pub(super) fn answer_services(&mut self, now: HostTime) {
        for (id, service) in std::mem::take(&mut self.services_to_answer) {
            let result = service_result(self.clipboard.as_deref_mut(), service);
            self.deliver(now, HostEventKind::ServiceReply { id, result });
        }
    }
}
