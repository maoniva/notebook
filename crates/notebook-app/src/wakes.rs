use host_contract::{HostRequest, HostTime};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Wakes {
    pub caret_blink: Option<HostTime>,
    pub momentum: Option<HostTime>,
    pub save: Option<HostTime>,
    pub list_drag_hold: Option<HostTime>,
    pub note_date_hold: Option<HostTime>,
    pub close_retry: Option<HostTime>,
    pub close_retry_until: Option<HostTime>,
    pub relative_dates: Option<HostTime>,
    pub spelling_pause: Option<HostTime>,
    pub spelling_menu: Option<HostTime>,
    pub pressed_switch_label: Option<HostTime>,
    pub settings_pane_after_slide: Option<HostTime>,
    asked: Option<HostTime>,
}

impl Wakes {
    pub const fn woken(&mut self) {
        self.asked = None;
    }

    pub fn caret_blink_is_due(&mut self, now: HostTime) -> bool {
        take_due(&mut self.caret_blink, now)
    }

    pub fn save_is_due(&mut self, now: HostTime) -> bool {
        take_due(&mut self.save, now)
    }

    pub fn list_drag_hold_is_due(&mut self, now: HostTime) -> bool {
        take_due(&mut self.list_drag_hold, now)
    }

    pub fn note_date_hold_is_due(&mut self, now: HostTime) -> bool {
        take_due(&mut self.note_date_hold, now)
    }

    pub fn close_retry_is_due(&mut self, now: HostTime) -> bool {
        take_due(&mut self.close_retry, now)
    }

    pub fn spelling_pause_is_due(&mut self, now: HostTime) -> bool {
        take_due(&mut self.spelling_pause, now)
    }

    pub fn spelling_menu_is_due(&mut self, now: HostTime) -> bool {
        take_due(&mut self.spelling_menu, now)
    }

    pub fn pressed_switch_label_is_due(&mut self, now: HostTime) -> bool {
        take_due(&mut self.pressed_switch_label, now)
    }

    pub fn settings_pane_after_slide_is_due(&mut self, now: HostTime) -> bool {
        take_due(&mut self.settings_pane_after_slide, now)
    }

    pub fn ask_for_the_earliest(&mut self, requests: &mut Vec<HostRequest>) {
        let earliest = [
            self.caret_blink,
            self.momentum,
            self.save,
            self.list_drag_hold,
            self.note_date_hold,
            self.close_retry,
            self.relative_dates,
            self.spelling_pause,
            self.spelling_menu,
            self.pressed_switch_label,
            self.settings_pane_after_slide,
        ]
        .into_iter()
        .flatten()
        .min();
        if earliest.is_some() && earliest != self.asked {
            self.asked = earliest;
            requests.extend(earliest.map(HostRequest::WakeAt));
        }
    }
}

fn take_due(wake: &mut Option<HostTime>, now: HostTime) -> bool {
    let due = wake.is_some_and(|time| time <= now);
    if due {
        *wake = None;
    }
    due
}
