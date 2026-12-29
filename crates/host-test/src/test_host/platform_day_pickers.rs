use host_contract::{
    App, DayPickers, DaysSinceEpoch, EventOutcome, KeyEvent, KeyState, PlatformDayPicker,
    RequestId, ServiceRequest, ServiceResult,
};

use super::TestHost;

impl<A: App> TestHost<A> {
    /// The day picker of the platform's that is open, on the day it shows picked now, or `None`.
    #[must_use]
    pub fn platform_day_picker(&self) -> Option<&PlatformDayPicker> {
        self.platform_day_pickers
            .now_open()
            .map(|(_, picker)| picker)
    }

    /// Picks `day` in the open day picker of the platform's, which the app hears of only once Done is pressed.
    ///
    /// # Panics
    ///
    /// Panics if no day picker is open.
    pub fn pick_platform_day(&mut self, day: DaysSinceEpoch) {
        let (_, picker) = self
            .platform_day_pickers
            .now_open_mut()
            .expect("a day picker of the platform's is open");
        picker.day = day;
    }

    /// Presses Done in the open day picker of the platform's, which closes it.
    ///
    /// # Panics
    ///
    /// Panics if no day picker is open.
    pub fn press_done_in_platform_day_picker(&mut self) -> EventOutcome {
        let day = self.platform_day_picker().map(|picker| picker.day);
        self.answer_open_day_picker(day)
    }

    /// Closes the open day picker of the platform's with no day set, as Cancel and a drag down of its sheet do.
    ///
    /// # Panics
    ///
    /// Panics if no day picker is open.
    pub fn give_up_platform_day_picker(&mut self) -> EventOutcome {
        self.answer_open_day_picker(None)
    }

    fn answer_open_day_picker(&mut self, day: Option<DaysSinceEpoch>) -> EventOutcome {
        let (id, _) = self
            .platform_day_pickers
            .now_open()
            .expect("a day picker of the platform's is open");
        self.answer_service(id, ServiceResult::DayPicked(day))
    }

    pub(super) fn keep_platform_day_picker(&mut self, id: RequestId, service: &ServiceRequest) {
        if let ServiceRequest::ShowDayPicker(picker) = service {
            assert_eq!(
                self.state.abilities.day_pickers,
                DayPickers::Platform,
                "the app asked a host that shows no day pickers for one"
            );
            self.platform_day_pickers.keep(id, picker.clone());
        }
    }

    pub(super) fn keep_platform_day_picker_to_close(&mut self, id: RequestId) {
        assert!(
            self.used_request_ids.contains(&id),
            "the app closed the day picker of {id:?}, which it never asked for"
        );
        self.platform_day_pickers.keep_to_close(id);
    }

    pub(super) fn close_and_open_platform_day_pickers(&mut self) {
        loop {
            if let Some(id) = self.platform_day_pickers.next_to_close() {
                if self.unanswered_request_ids.contains(&id) {
                    self.answer_service(id, ServiceResult::DayPicked(None));
                }
            } else if self.platform_menu().is_none()
                && self.platform_alert().is_none()
                && self.platform_day_pickers.open_next()
            {
                assert!(
                    self.text_input_content_type.is_none(),
                    "the app still takes text input as a day picker of the platform's opens"
                );
                self.cancel_presses_that_are_down();
            } else {
                return;
            }
        }
    }

    pub(super) fn platform_day_picker_takes_key(&mut self, key: &KeyEvent) -> bool {
        if self.platform_day_picker().is_none() {
            return false;
        }
        if key.state == KeyState::Released {
            self.pressed_keys.remove(&key.key);
        }
        true
    }
}
