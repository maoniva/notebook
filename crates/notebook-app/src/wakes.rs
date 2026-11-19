use host_contract::{HostRequest, HostTime};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Wakes {
    pub caret_blink: Option<HostTime>,
    pub momentum: Option<HostTime>,
    pub save: Option<HostTime>,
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

    pub fn ask_for_the_earliest(&mut self, requests: &mut Vec<HostRequest>) {
        let earliest = [self.caret_blink, self.momentum, self.save]
            .into_iter()
            .flatten()
            .min();
        if earliest.is_some() && earliest != self.asked {
            self.asked = earliest;
            requests.extend(earliest.map(HostRequest::WakeAt));
        }
    }
}
