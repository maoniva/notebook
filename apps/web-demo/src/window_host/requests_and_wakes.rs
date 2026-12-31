use host_contract::{App, HostEvent, HostEventKind, HostRequest, HostTime, TextInputRequest};
use part_timing::time_part;

use super::{WindowChange, WindowHost};
use crate::timed_parts::{PASS_THREAD_WAKES, TAKE_APP_REQUESTS};

impl<A: App> WindowHost<A> {
    /// Tells the app a thread woke it, if one did since the last time.
    pub fn pass_thread_wakes(&mut self, now: HostTime) {
        while time_part(PASS_THREAD_WAKES, || self.thread_wakes.take()) {
            self.app.handle_event(HostEvent {
                time: now,
                kind: HostEventKind::WokenByThread,
            });
            self.take_app_requests();
        }
    }

    pub(super) fn take_app_requests(&mut self) {
        time_part(TAKE_APP_REQUESTS, || self.untimed_take_app_requests());
    }

    fn untimed_take_app_requests(&mut self) {
        let mut requests = Vec::new();
        self.app.drain_requests(&mut requests);
        let mut end_composing = false;
        if let Some(kept) = self.kept_requests.as_mut() {
            kept.extend(requests.iter().cloned());
        }
        for request in requests {
            match request {
                HostRequest::Frame => self.frame_wanted = true,
                HostRequest::WakeAt(time) => self.wake_at = Some(time),
                HostRequest::Service { id, service } if self.kept_requests.is_none() => {
                    self.services_to_answer.push((id, service));
                }
                HostRequest::Close => self.close_wanted = self.close_requested,
                HostRequest::PointerShape(shape) => self.pointer_shape_wanted = Some(shape),
                HostRequest::TextInput(TextInputRequest::Start { content_type, .. }) => {
                    self.start_input_method(content_type);
                }
                HostRequest::TextInput(TextInputRequest::Stop) => self.stop_input_method(),
                HostRequest::TextInput(TextInputRequest::Changed(_)) => {
                    self.input_method.stale = true;
                }
                HostRequest::TextInput(TextInputRequest::EndComposing) => end_composing = true,
                HostRequest::SetMinimumWindowSize(size) => {
                    self.window_changes.push(WindowChange::LeastSize(size));
                }
                HostRequest::GrowWindow { left, right, .. } => {
                    self.window_changes.push(WindowChange::Grow { left, right });
                }
                HostRequest::SetAppearance(asked) => {
                    let appearance = asked.on_platform(self.state.preferences.appearance);
                    self.window_changes
                        .push(WindowChange::Appearance(appearance));
                }
                HostRequest::Service { .. }
                | HostRequest::TextInput(TextInputRequest::RaiseKeyboard)
                | HostRequest::SetScroller(_)
                | HostRequest::RemoveScroller(_)
                | HostRequest::SetMenuBar(_)
                | HostRequest::CloseMenu(_)
                | HostRequest::CloseAlert(_)
                | HostRequest::CloseDayPicker(_)
                | HostRequest::AlertFieldChecked(..)
                | HostRequest::SetWindowButtonsOpacity(_)
                | HostRequest::SetWindowEdgeOpacity(_)
                | HostRequest::ShowEditMenu
                | HostRequest::LookUp(_)
                | HostRequest::ShowSheet { .. }
                | HostRequest::CloseSheet => {}
            }
        }
        if end_composing {
            self.end_platform_composition();
            self.untimed_take_app_requests();
        }
    }
}
