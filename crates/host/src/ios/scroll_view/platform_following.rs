use host_contract::{Appearance, HostTime, Preferences};
use objc2::runtime::AnyObject;
use objc2::{DefinedClass, sel};

use super::HostScrollView;
use crate::apple::ScrollerHost;
use crate::fallback_preferences::fallback_preferences;
use crate::ios::keyboard_following::KeyboardMove;

const IOS_BODY_TEXT_SIZE: u16 = 17;

impl HostScrollView {
    pub(super) fn start_following_keyboard(&self) {
        let target: &AnyObject = self.as_ref();
        self.ivars().keyboard.start(target, sel!(followKeyboard:));
    }

    pub(super) fn report_keyboard(&self) {
        let keyboard = &self.ivars().keyboard;
        if let Some(KeyboardMove { covered }) = keyboard.moved(self.isTracking()) {
            self.note_happening("keyboard moved", &format!("covered={covered:?}"));
            if self
                .with_host(|host, now| host.set_keyboard(covered, now))
                .is_none()
            {
                keyboard.forget_last_move();
            }
        }
    }

    pub(super) fn set_wake_timer(&self, wake_at: Option<HostTime>, now: HostTime) {
        let target: &AnyObject = self.as_ref();
        // SAFETY: the scroll view answers `wakeTimerFired:` with the timer as its one argument, on the main thread.
        unsafe {
            self.ivars()
                .wake_timer
                .borrow_mut()
                .set(wake_at, now, target);
        }
    }

    pub(super) fn wake_app(&self) {
        self.ivars().wake_timer.borrow_mut().fired();
        let _ = self.with_host(ScrollerHost::wake_if_due);
    }
}

pub const fn ios_preferences(appearance: Appearance) -> Preferences {
    Preferences {
        body_text_size: IOS_BODY_TEXT_SIZE,
        ..fallback_preferences(appearance)
    }
}
