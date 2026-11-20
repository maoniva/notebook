use host_contract::WindowPlace;
use objc2::{DefinedClass, MainThreadOnly};
use objc2_app_kit::NSScreen;

use super::HostContentView;
use crate::macos::window_placing::{AppKitWindowFrame, window_place};

impl HostContentView {
    /// Tells the app where the window is now, if that changed since it was last told.
    pub fn report_window_place(&self) {
        if let Some(place) = self.window_place_now() {
            let _ = self.with_host(|host, now| host.report_window_place(place, now));
        }
    }

    /// Keeps `place` as where the window returns to when it is no longer zoomed, for a window that opens zoomed.
    pub fn note_place_before_zoomed(&self, place: WindowPlace) {
        self.ivars().following.borrow_mut().before_zoomed = Some(WindowPlace {
            maximised: false,
            ..place
        });
    }

    /// Where the window is now, with the size of the view as its inside, and the place before it was zoomed while it
    /// is zoomed.
    pub(super) fn window_place_now(&self) -> Option<WindowPlace> {
        let window = self.window()?;
        let main_display = NSScreen::screens(self.mtm()).firstObject()?;
        let frame = window.frame();
        let inside = self.bounds().size;
        let zoomed = window.isZoomed();
        let mut following = self.ivars().following.borrow_mut();
        let place = window_place(
            AppKitWindowFrame {
                frame: (
                    frame.origin.x,
                    frame.origin.y,
                    frame.size.width,
                    frame.size.height,
                ),
                inside: (inside.width, inside.height),
                zoomed,
                main_display_height: main_display.frame().size.height,
            },
            following.before_zoomed,
        );
        if !zoomed {
            following.before_zoomed = Some(place);
        }
        Some(place)
    }
}
