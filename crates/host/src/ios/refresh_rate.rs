#[cfg(target_os = "ios")]
use objc2::rc::Retained;
#[cfg(target_os = "ios")]
use objc2::runtime::{AnyObject, Sel};
#[cfg(target_os = "ios")]
use objc2_foundation::{NSRunLoop, NSRunLoopCommonModes};
#[cfg(target_os = "ios")]
use objc2_quartz_core::{CADisplayLink, CAFrameRateRange};

/// The refreshes a second a display link of the iOS host asks for, as `CAFrameRateRange` takes them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RefreshRates {
    /// The fewest refreshes a second the host accepts.
    pub minimum: f32,
    /// The most it can use.
    pub maximum: f32,
    /// The rate it asks for.
    pub preferred: f32,
}

/// What the iOS host asks for while the notebook scrolls: up to 120 refreshes a second, and no fewer than 80.
///
/// Those are the rates of the fastest iPhone displays, so that the text moves as smoothly as `UITextView`'s
/// (`docs/research/iphone-scroll-smoothness.md`). A display with 60 refreshes a second gives its own.
pub const MOVING_REFRESH_RATES: RefreshRates = RefreshRates {
    minimum: 80.0,
    maximum: 120.0,
    preferred: 120.0,
};

/// A display link that calls `selector` on `target` at each refresh of the screen, at [`MOVING_REFRESH_RATES`], on
/// the main run loop in its common modes, until it is invalidated.
///
/// # Safety
///
/// `target` must define `selector`, taking the display link as its one argument, and is held strongly until the link
/// is invalidated.
#[cfg(target_os = "ios")]
pub unsafe fn moving_display_link(target: &AnyObject, selector: Sel) -> Retained<CADisplayLink> {
    // SAFETY: the caller promises that `target` defines `selector` taking the display link.
    let display_link = unsafe { CADisplayLink::displayLinkWithTarget_selector(target, selector) };
    display_link.setPreferredFrameRateRange(CAFrameRateRange {
        minimum: MOVING_REFRESH_RATES.minimum,
        maximum: MOVING_REFRESH_RATES.maximum,
        preferred: MOVING_REFRESH_RATES.preferred,
    });
    // SAFETY: `NSRunLoopCommonModes` is a constant string that Foundation defines and never frees, and the link is
    // added to the main run loop, on whose thread it then calls `target`.
    unsafe {
        display_link.addToRunLoop_forMode(&NSRunLoop::mainRunLoop(), NSRunLoopCommonModes);
    };
    display_link
}
