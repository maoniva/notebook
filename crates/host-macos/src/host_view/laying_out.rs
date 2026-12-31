use host_apple::{MainThreadWake, ScrollerHost, StartingState, signed_for_keychain};
use host_contract::{App, HostAbilities, HostTime};
use objc2::rc::Weak;
use objc2::{DefinedClass, MainThreadOnly};

use super::platform_services::use_platform_services;
use super::{HostContentView, Running};
use crate::host_views::{lay_out_pass, preferences_of, view_size_of, window_growth_of};
use crate::macos_abilities;

impl HostContentView {
    pub(super) fn lay_out(&self) {
        let wants_close = {
            let Ok(mut running) = self.ivars().running.try_borrow_mut() else {
                return;
            };
            self.lay_out_running(&mut running)
        };
        self.follow_app();
        if wants_close {
            self.end_program();
        }
    }

    fn start_host(
        &self,
        app: Box<dyn App>,
        starting: StartingState,
        now: HostTime,
    ) -> ScrollerHost<Box<dyn App>> {
        let keeps_secrets = starting.abilities.secrets == host_contract::Secrets::Shared;
        let mut host = ScrollerHost::new(app, starting, now);
        use_platform_services(&mut host, keeps_secrets);
        let content_view = Weak::new(self);
        let wake = MainThreadWake::new(self.mtm(), move || {
            if let Some(content_view) = content_view.load() {
                content_view.note_happening("woken by a thread", "");
                let host_wants_layout = content_view.with_host(|host, now| {
                    host.pass_thread_wakes(now);
                    host.wants_layout()
                });
                if host_wants_layout.unwrap_or(true) {
                    content_view.layoutSubtreeIfNeeded();
                }
            }
        });
        host.signal_thread_wakes_with(move || wake.wake());
        host
    }

    fn lay_out_running(&self, running: &mut Running) -> bool {
        let Some(view) = view_size_of(self) else {
            return false;
        };
        let now = HostTime(running.timing.started.elapsed());
        let preferences = preferences_of(self, self.ivars().time_zone.borrow().clone());
        let window_growth = window_growth_of(self);
        let host = match (running.host.as_mut(), running.waiting_app.take()) {
            (Some(host), _) => {
                host.resize(view, now);
                host.set_preferences(preferences, now);
                host.set_window_growth(window_growth, now);
                host
            }
            (None, Some(app)) => {
                let mut host = self.start_host(
                    app,
                    StartingState {
                        view,
                        abilities: HostAbilities {
                            window_growth,
                            ..macos_abilities(signed_for_keychain())
                        },
                        preferences,
                        gesture_values: host_contract::GestureValues::LEFT_TO_THE_KIT,
                        window_focused: self.ivars().window_focused.get(),
                    },
                    now,
                );
                if let Some(place) = self.window_place_now() {
                    host.report_window_place(place, now);
                }
                running.host.insert(host)
            }
            (None, None) => return false,
        };
        let presented = lay_out_pass(
            host,
            &mut running.views,
            now,
            running.timing.frame_log.as_mut(),
        );
        if host.wants_layout()
            && let Some(lay_out_again) = self.ivars().lay_out_again.get()
        {
            lay_out_again.wake();
        }
        let wants_close = host.wants_close();
        self.after_lay_out_pass(running, presented);
        wants_close
    }
}
