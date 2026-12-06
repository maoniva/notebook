use geometry::{Size, pixels_from_whole, whole_pixels_nearest};
use host_contract::{ScreenPosition, WindowPlace};
use notebook_store::SavedWindowPlace;

use super::NotebookShell;

impl NotebookShell {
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
    u32::try_from(whole_pixels_nearest(f64::from(length)))
        .unwrap_or(0)
        .max(1)
}
