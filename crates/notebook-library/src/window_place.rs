use notebook_store::SavedWindowPlace;

use crate::OpenLibrary;

impl OpenLibrary {
    /// The window's place saved in the library file, which [`Self::open`] asked for right after opening it, waiting
    /// for storage to answer; `None` when none is saved or storage failed.
    pub fn window_place_at_open(&mut self) -> Option<SavedWindowPlace> {
        self.wait_for_replies();
        self.saving.saved_window_place()
    }

    /// Notes where the window is now, to be saved with the next save when it differs from the place saved.
    pub const fn place_window(&mut self, place: SavedWindowPlace) {
        self.saving.place_window(place);
    }
}
