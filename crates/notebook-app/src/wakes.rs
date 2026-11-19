use host_contract::{HostRequest, HostTime};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Wakes {
    pub caret_blink: Option<HostTime>,
    pub momentum: Option<HostTime>,
    pub save: Option<HostTime>,
    pub list_drag_hold: Option<HostTime>,
    asked: Option<HostTime>,
}

impl Wakes {
    pub const fn woken(&mut self) {
        self.asked = None;
    }

    pub fn caret_blink_is_due(&mut self, now: HostTime) -> bool {
        let due = self.caret_blink.is_some_and(|time| time <= now);
        if due {
            self.caret_blink = None;
        }
        due
    }

    pub fn save_is_due(&mut self, now: HostTime) -> bool {
        let due = self.save.is_some_and(|time| time <= now);
        if due {
            self.save = None;
        }
        due
    }

    pub fn list_drag_hold_is_due(&mut self, now: HostTime) -> bool {
        let due = self.list_drag_hold.is_some_and(|time| time <= now);
        if due {
            self.list_drag_hold = None;
        }
        due
    }

    pub fn ask_for_the_earliest(&mut self, requests: &mut Vec<HostRequest>) {
        let earliest = [
            self.caret_blink,
            self.momentum,
            self.save,
            self.list_drag_hold,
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
