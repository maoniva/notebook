use geometry::{Size, pixels_from_whole, whole_pixels_at_most};
use host_contract::{ScreenPosition, WindowPlace};
use notebook_store::SavedWindowPlace;

use super::NotebookApp;

impl NotebookApp {
    /// The window's place saved in the library file, for the host to open the window at, waiting for storage to
    /// open the file and read it.
    pub(super) fn saved_window_place(&mut self) -> Option<WindowPlace> {
        self.library
            .window_place_at_open()
            .map(|saved| WindowPlace {
                size: Size::new(
                    pixels_from_whole(i32::try_from(saved.width).unwrap_or(i32::MAX)),
                    pixels_from_whole(i32::try_from(saved.height).unwrap_or(i32::MAX)),
                ),
                position: saved.position.map(|(x, y)| ScreenPosition { x, y }),
                maximised: saved.maximised,
            })
    }

    pub(super) fn follow_window_place(&mut self, place: WindowPlace) {
        self.library.place_window(SavedWindowPlace {
            width: nearest_whole_pixels(place.size.width),
            height: nearest_whole_pixels(place.size.height),
            position: place.position.map(|position| (position.x, position.y)),
            maximised: place.maximised,
        });
    }
}

fn nearest_whole_pixels(length: f32) -> u32 {
    u32::try_from(whole_pixels_at_most(length + 0.5))
        .unwrap_or(0)
        .max(1)
}
