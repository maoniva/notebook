use std::cell::RefCell;

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Sel};
use objc2_quartz_core::CADisplayLink;

use crate::ios::refresh_rate::moving_display_link;

/// A display link that asks the screen for [`MOVING_REFRESH_RATES`](crate::ios::MOVING_REFRESH_RATES) from when it
/// starts until it stops. The scroll view runs one from the start of a drag until its momentum ends, so that UIKit
/// runs the layout pass that draws each frame as often: an iPhone with a display of 120 hertz may otherwise hold an
/// app's own drawing to 60 refreshes a second. It runs another for a single refresh, to present a frame held from the
/// commit before.
#[derive(Default)]
pub struct MovingRefreshes {
    display_link: RefCell<Option<Retained<CADisplayLink>>>,
}

impl MovingRefreshes {
    /// Asks for the moving rates, calling `tick` on `target` at each refresh, unless it already does.
    ///
    /// # Safety
    ///
    /// `target` must define `tick`, taking the display link as its one argument; it is held strongly until
    /// [`MovingRefreshes::stop`].
    pub unsafe fn start(&self, target: &AnyObject, tick: Sel) {
        if self.display_link.borrow().is_some() {
            return;
        }
        // SAFETY: the caller promises that `target` defines `tick` taking the display link.
        let display_link = unsafe { moving_display_link(target, tick) };
        self.display_link.replace(Some(display_link));
    }

    /// Stops asking.
    pub fn stop(&self) {
        if let Some(display_link) = self.display_link.take() {
            display_link.invalidate();
        }
    }
}
