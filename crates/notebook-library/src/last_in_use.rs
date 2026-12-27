use notebook_model::Time;

use crate::OpenLibrary;
use crate::saving::ViewToSave;

impl OpenLibrary {
    /// Saves as [`Self::save`] does as the person leaves the app at `now`, and saves that time as when the library was
    /// last in use, whether or not anything else is unsaved. Every later save says the same, until
    /// [`Self::person_came_back`].
    pub fn save_on_leaving(&mut self, view: Option<ViewToSave>, now: Time) -> bool {
        self.saving.person_left(now);
        self.save(view, now)
    }

    /// Takes it that the person came back to the app, so that a save says the library is in use as it is sent, and says
    /// when they had left.
    pub const fn person_came_back(&mut self) -> Option<Time> {
        self.saving.person_came_back()
    }

    /// When the library was last in use before this opened it, which [`Self::open`] asked for right after opening the
    /// file, waiting for storage to answer; `None` when no save has said so or storage failed.
    pub fn last_in_use_at_open(&mut self) -> Option<Time> {
        self.wait_for_replies();
        self.saving.last_in_use_at_open()
    }
}
