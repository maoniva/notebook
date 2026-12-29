use host_contract::{App, HostEventKind, PointerEvent, PointerPhase};

use super::TestHost;

impl<A: App> TestHost<A> {
    pub(super) fn has_open_shown_by_platform(&self) -> bool {
        self.platform_menu().is_some()
            || self.platform_alert().is_some()
            || self.platform_day_picker().is_some()
    }

    pub(super) fn shown_by_platform_takes_pointer(&mut self, pointer: &PointerEvent) -> bool {
        let menu_is_open = self.platform_menu().is_some();
        if !self.has_open_shown_by_platform() {
            return self.presses.follow_and_say_if_taken(pointer);
        }
        if pointer.phase == PointerPhase::Down {
            self.presses.take_press(pointer.pointer);
            if menu_is_open {
                self.close_platform_menu();
            }
        } else {
            self.presses.follow_and_say_if_taken(pointer);
        }
        true
    }

    pub(super) fn cancel_presses_that_are_down(&mut self) {
        self.forget_finger_on_a_row();
        for end in self.presses.take_cancels_of_presses_down() {
            self.deliver(HostEventKind::Pointer(end));
        }
    }
}
