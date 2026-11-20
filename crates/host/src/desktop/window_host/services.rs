use host_contract::{App, HostEventKind, HostTime, ServiceFailure, ServiceRequest, ServiceResult};

use super::WindowHost;
use crate::desktop::platform_clipboard::PlatformClipboard;

impl<A: App> WindowHost<A> {
    /// Answers the app's clipboard requests from `clipboard` from now on, in place of answering them unavailable.
    /// Every other service stays unavailable.
    pub fn use_clipboard(&mut self, clipboard: Box<dyn PlatformClipboard>) {
        self.clipboard = Some(clipboard);
    }

    pub(super) fn answer_services(&mut self, now: HostTime) {
        for (id, service) in std::mem::take(&mut self.services_to_answer) {
            let result = self.service_result(service);
            self.deliver(now, HostEventKind::ServiceReply { id, result });
        }
    }

    fn service_result(&mut self, service: ServiceRequest) -> ServiceResult {
        let unavailable = ServiceResult::Failed(ServiceFailure::Unavailable);
        let Some(clipboard) = self.clipboard.as_mut() else {
            return unavailable;
        };
        let answer = match service {
            ServiceRequest::PlayHaptic(_) => return unavailable,
            ServiceRequest::WriteClipboard(content) => clipboard
                .write(&content)
                .map(|()| ServiceResult::ClipboardWritten),
            ServiceRequest::ReadClipboard { formats } => {
                clipboard.read(&formats).map(ServiceResult::ClipboardRead)
            }
            ServiceRequest::CheckClipboard { formats } => clipboard.read(&formats).map(|content| {
                ServiceResult::ClipboardChecked(!content.representations.is_empty())
            }),
        };
        answer.unwrap_or_else(ServiceResult::Failed)
    }
}
