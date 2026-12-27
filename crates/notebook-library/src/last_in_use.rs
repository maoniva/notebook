use notebook_model::Time;

use crate::OpenLibrary;
use crate::saving::ViewToSave;

impl OpenLibrary {
    /// Saves as [`Self::save`] does as the person leaves the app at `now`, and saves that time as when the library was
    /// last in use, whether or not anything else is unsaved. Every later save says the same, until
    /// [`Self::take_time_left`].
    pub fn save_on_leaving(&mut self, view: Option<ViewToSave>, now: Time) -> bool {
        self.saving.person_left(now);
        self.save(view, now)
    }

    /// Takes back when the person left, as they come back to the app, so that from now on a save says the library is in
    /// use as it is sent; `None` when they had not left.
    pub const fn take_time_left(&mut self) -> Option<Time> {
        self.saving.take_time_left()
    }

    /// When the library was last in use before this opened it, which [`Self::open`] asked for right after opening the
    /// file, waiting for storage to answer; `None` when no save has said so or storage failed.
    pub fn last_in_use_at_open(&mut self) -> Option<Time> {
        self.wait_for_replies();
        self.saving.last_in_use_at_open()
    }
}
