use host_contract::{ClipboardContent, HostRequest, ServiceRequest, ServiceResult};

use super::ControlsRun;

impl ControlsRun {
    pub(super) fn answer_clipboard(&mut self) {
        loop {
            let requests = self.host.take_requests();
            self.haptics.take_requests(&requests);
            self.text_input_requests.take_requests(&requests);
            let services: Vec<_> = requests
                .into_iter()
                .filter_map(|request| match request {
                    HostRequest::Service { id, service } => Some((id, service)),
                    _ => None,
                })
                .collect();
            if services.is_empty() {
                return;
            }
            for (id, service) in services {
                let result = match service {
                    ServiceRequest::WriteClipboard(content) => {
                        self.clipboard = Some(content);
                        ServiceResult::ClipboardWritten
                    }
                    ServiceRequest::ReadClipboard { .. } => ServiceResult::ClipboardRead(
                        self.clipboard.clone().unwrap_or(ClipboardContent {
                            representations: Vec::new(),
                        }),
                    ),
                    _ => continue,
                };
                self.host.answer_service(id, result);
            }
        }
    }

    pub(super) fn check_clipboard(&self, expected: &str) -> Result<(), String> {
        let held = self
            .clipboard
            .as_ref()
            .and_then(ClipboardContent::plain_text);
        if held == Some(expected) {
            return Ok(());
        }
        Err(format!(
            "expected the clipboard to hold the plain text {expected:?}, but it holds {held:?}"
        ))
    }
}
