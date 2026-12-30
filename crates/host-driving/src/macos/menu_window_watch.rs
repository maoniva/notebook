use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::time::Duration;

use objc2_core_foundation::{CFArray, CFDictionary, CFNumber, CFRetained, CFString, CFType};
use objc2_core_graphics::{
    CGWindowListCopyWindowInfo, CGWindowListOption, kCGNullWindowID, kCGWindowAlpha,
    kCGWindowLayer, kCGWindowOwnerPID,
};
use objc2_quartz_core::CACurrentMediaTime;

use crate::scroll_trace::{AwaitedMenuWindow, MenuInput, MenuMoment};

const LAYER_OF_AN_OPEN_MENU: i32 = 101;
const BETWEEN_LOOKS: Duration = Duration::from_millis(1);

type WindowInfo = CFDictionary<CFString, CFType>;

/// Watches the screen for a window of an open `NSMenu` of this program's from a thread of its own, since the main
/// thread is inside the menu's own loop while one is open.
pub struct MenuWindowWatch {
    inputs: Sender<MenuInput>,
    seen: Receiver<(f64, MenuMoment)>,
}

impl MenuWindowWatch {
    /// A watch whose thread rests until the menu is given an input.
    pub fn start() -> Self {
        let (inputs, inputs_given) = mpsc::channel();
        let (saw, seen) = mpsc::channel();
        std::thread::spawn(move || look_after_each(&inputs_given, &saw));
        Self { inputs, seen }
    }

    /// Looks for what follows `input` from now until it is seen, as [`AwaitedMenuWindow`] says.
    pub fn input_given(&self, input: MenuInput) {
        if self.inputs.send(input).is_err() {
            eprintln!("the thread that looks for a menu's window has ended");
        }
    }

    /// Ends the thread, and gives each moment it saw with when, in seconds of Core Animation's clock.
    pub fn finish(self) -> Vec<(f64, MenuMoment)> {
        drop(self.inputs);
        self.seen.iter().collect()
    }
}

fn look_after_each(inputs: &Receiver<MenuInput>, saw: &Sender<(f64, MenuMoment)>) {
    let mut awaited = AwaitedMenuWindow::default();
    let mut said_a_look_failed = false;
    while let Ok(input) = inputs.recv() {
        awaited.input_given(input);
        while awaited.waits() {
            let window_shows = menu_window_shows();
            if window_shows.is_none() && !std::mem::replace(&mut said_a_look_failed, true) {
                eprintln!("a look for the menu's window failed: the window server gave no list");
            }
            if let Some(moment) = awaited.looked(window_shows)
                && saw.send((CACurrentMediaTime(), moment)).is_err()
            {
                return;
            }
            match inputs.recv_timeout(BETWEEN_LOOKS) {
                Ok(next) => awaited.input_given(next),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    }
}

fn menu_window_shows() -> Option<bool> {
    let windows =
        CGWindowListCopyWindowInfo(CGWindowListOption::OptionOnScreenOnly, kCGNullWindowID)?;
    // SAFETY: `CGWindowListCopyWindowInfo` gives an array of dictionaries whose keys are strings, as its
    // documentation says, and each value of a dictionary is a Core Foundation object.
    let windows = unsafe { CFRetained::cast_unchecked::<CFArray<WindowInfo>>(windows) };
    Some(
        windows
            .iter()
            .any(|window| is_an_open_menu_of_ours(&window)),
    )
}

fn is_an_open_menu_of_ours(window: &WindowInfo) -> bool {
    // SAFETY: the three keys are constants Core Graphics defines before any code runs and never frees.
    let (owner, layer, alpha) = unsafe { (kCGWindowOwnerPID, kCGWindowLayer, kCGWindowAlpha) };
    let number = |key: &CFString| {
        window
            .get(key)
            .and_then(|value| value.downcast::<CFNumber>().ok())
    };
    number(layer).and_then(|layer| layer.as_i32()) == Some(LAYER_OF_AN_OPEN_MENU)
        && number(owner)
            .and_then(|owner| owner.as_i64())
            .is_some_and(|owner| owner == i64::from(std::process::id()))
        && number(alpha)
            .and_then(|alpha| alpha.as_f64())
            .is_some_and(|alpha| alpha > 0.0)
}
