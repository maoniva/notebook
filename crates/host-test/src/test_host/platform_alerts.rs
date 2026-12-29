use super::TestHost;
use super::shown_in_turn::ShownInTurn;
use host_contract::{
    AlertAnswer, AlertButton, AlertButtonKind, AlertFieldCheck, Alerts, App, EventOutcome,
    HostEventKind, InputContentType, InputOffset, InputSelection, Key, KeyEvent, KeyState,
    ModifierKey, NamedKey, PlatformAlert, RequestId, ServiceRequest, ServiceResult,
};

#[derive(Debug, Default)]
pub(super) struct PlatformAlerts {
    pub(super) shown: ShownInTurn<PlatformAlert>,
    field_is_all_selected: bool,
    field_waits_for_its_check: bool,
}

impl PlatformAlerts {
    fn text(&self) -> Option<&str> {
        let (_, alert) = self.shown.open()?;
        alert.field.as_ref().map(|field| field.text.as_str())
    }
}

impl<A: App> TestHost<A> {
    /// The alert of the platform's that is open, its field with the text it holds now and what the app last said of
    /// it, or `None`.
    #[must_use]
    pub fn platform_alert(&self) -> Option<&PlatformAlert> {
        self.platform_alerts.shown.open().map(|(_, alert)| alert)
    }

    /// The selection of the open alert's field, in UTF-8 bytes of its text: all of it as the alert opens and after
    /// select all, and otherwise a caret at its end. `None` when no alert with a field is open.
    #[must_use]
    pub fn platform_alert_field_selection(&self) -> Option<InputSelection> {
        let end = InputOffset(self.platform_alerts.text()?.len());
        let anchor = if self.platform_alerts.field_is_all_selected {
            InputOffset(0)
        } else {
            end
        };
        Some(InputSelection { anchor, head: end })
    }

    /// Presses the button at `place` of the open alert of the platform's, which closes it.
    ///
    /// # Panics
    ///
    /// Panics if no alert is open, or it has no such button or one that is disabled, which no person could press.
    pub fn press_platform_alert_button(&mut self, place: usize) -> EventOutcome {
        let alert = self
            .platform_alert()
            .expect("an alert of the platform's is open");
        let button = alert.buttons.get(place);
        assert!(
            button.is_some_and(|button| !alert.disables(button)),
            "button {place} of the alert \"{}\" can be pressed",
            alert.title
        );
        self.answer_open_alert(Some(place))
    }

    fn answer_open_alert(&mut self, button: Option<usize>) -> EventOutcome {
        let text = self.platform_alerts.text().map(str::to_owned);
        let (id, _) = self
            .platform_alerts
            .shown
            .open()
            .expect("an alert of the platform's is open");
        self.answer_service(
            id,
            ServiceResult::AlertAnswered(AlertAnswer { button, text }),
        )
    }

    pub(super) fn keep_platform_alert(&mut self, id: RequestId, service: &ServiceRequest) {
        if let ServiceRequest::ShowAlert(alert) = service {
            assert_eq!(
                self.state.abilities.alerts,
                Alerts::Platform,
                "the app asked a host that shows no alerts for one"
            );
            self.platform_alerts.shown.keep(id, alert.clone());
        }
    }

    pub(super) fn keep_platform_alert_to_close(&mut self, id: RequestId) {
        assert!(
            self.used_request_ids.contains(&id),
            "the app closed the alert of {id:?}, which it never asked for"
        );
        self.platform_alerts.shown.keep_to_close(id);
    }

    pub(super) fn show_alert_field_check(&mut self, id: RequestId, check: &AlertFieldCheck) {
        let alerts = &mut self.platform_alerts;
        if let Some((open, alert)) = alerts.shown.open_mut()
            && open == id
            && let Some(field) = alert.field.as_mut()
        {
            field.check = check.clone();
            alerts.field_waits_for_its_check = false;
        }
    }

    pub(super) fn close_and_open_platform_alerts(&mut self) {
        loop {
            if let Some(id) = self.platform_alerts.shown.next_to_close() {
                self.close_alert_the_app_gave_up(id);
            } else if self.platform_menu().is_none() && self.platform_alerts.shown.open_next() {
                self.follow_opened_alert();
            } else {
                return;
            }
        }
    }

    fn close_alert_the_app_gave_up(&mut self, id: RequestId) {
        let is_open = (self.platform_alerts.shown.open()).is_some_and(|(open, _)| open == id);
        if is_open {
            self.answer_open_alert(None);
        } else if self.unanswered_request_ids.contains(&id) {
            self.answer_service(id, ServiceResult::AlertAnswered(AlertAnswer::default()));
        }
    }

    pub(super) fn start_text_input(&mut self, content_type: InputContentType) {
        let alerts = &self.platform_alerts.shown;
        assert!(
            alerts.open().is_none_or(|(id, _)| alerts.is_to_close(id)),
            "the app started text input under an open alert of the platform's"
        );
        self.text_input_content_type = Some(content_type);
    }

    fn follow_opened_alert(&mut self) {
        assert!(
            self.text_input_content_type.is_none(),
            "the app still takes text input as an alert of the platform's opens"
        );
        self.platform_alerts.field_is_all_selected = true;
        self.cancel_presses_the_opening_one_takes();
    }

    pub(super) fn platform_alert_takes_key(&mut self, key: &KeyEvent) -> bool {
        let Some(alert) = self.platform_alert() else {
            return false;
        };
        if key.state == KeyState::Released {
            self.pressed_keys.remove(&key.key);
            return true;
        }
        let place_of = |kind| {
            let is_pressed = |button: &AlertButton| button.kind == kind;
            alert
                .buttons
                .iter()
                .position(|button| is_pressed(button) && !alert.disables(button))
        };
        match &key.key {
            Key::Named(NamedKey::Escape) => {
                if let Some(cancel) = place_of(AlertButtonKind::Cancel) {
                    self.press_platform_alert_button(cancel);
                }
            }
            Key::Named(NamedKey::Enter) => {
                if let Some(default) = place_of(AlertButtonKind::Default) {
                    self.press_platform_alert_button(default);
                }
            }
            Key::Named(NamedKey::Backspace) => self.delete_backward_in_alert_field(),
            Key::Character(letter)
                if letter == "a"
                    && (key.modifiers.contains(ModifierKey::Command)
                        || key.modifiers.contains(ModifierKey::Control)) =>
            {
                self.platform_alerts.field_is_all_selected = true;
            }
            _ => {
                if let Some(text) = &key.text {
                    self.platform_alert_field_takes_text(text);
                }
            }
        }
        true
    }

    fn delete_backward_in_alert_field(&mut self) {
        let Some(mut text) = self.platform_alerts.text().map(str::to_owned) else {
            return;
        };
        if self.platform_alerts.field_is_all_selected {
            text.clear();
        } else {
            text.pop();
        }
        self.change_alert_field(&text);
    }

    pub(crate) fn platform_alert_field_takes_text(&mut self, typed: &str) -> bool {
        let Some(held) = self.platform_alerts.text() else {
            return false;
        };
        let kept = if self.platform_alerts.field_is_all_selected {
            ""
        } else {
            held
        };
        let text = format!("{kept}{typed}");
        self.change_alert_field(&text);
        true
    }

    fn change_alert_field(&mut self, text: &str) {
        self.platform_alerts.field_is_all_selected = false;
        let Some((alert_id, alert)) = self.platform_alerts.shown.open_mut() else {
            return;
        };
        let Some(field) = alert.field.as_mut().filter(|field| field.text != text) else {
            return;
        };
        text.clone_into(&mut field.text);
        self.platform_alerts.field_waits_for_its_check = true;
        self.deliver(HostEventKind::AlertTextChanged {
            alert: alert_id,
            text: text.to_owned(),
        });
        assert!(
            !self.platform_alerts.field_waits_for_its_check || self.platform_alert().is_none(),
            "the app said nothing of the text \"{text}\" in the alert's field"
        );
    }
}
