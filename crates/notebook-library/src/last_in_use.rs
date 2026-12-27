use notebook_model::Time;

use crate::OpenLibrary;
use crate::saving::ViewToSave;

impl OpenLibrary {
    /// Saves as [`Self::save`] does as the person leaves the app at `now`, and saves that time as when the library was
    /// last in use, whether or not anything else is unsaved. A save storage refuses is tried again with the time then.
    pub fn save_on_leaving(&mut self, view: Option<ViewToSave>, now: Time) -> bool {
        self.saving.note_leaving();
        self.save(view, now)
    }

    /// When the library was last in use before this opened it, which [`Self::open`] asked for right after opening the
    /// file, waiting for storage to answer; `None` when no save has said so or storage failed.
    pub fn last_in_use_at_open(&mut self) -> Option<Time> {
        self.wait_for_replies();
        self.saving.last_in_use_at_open()
    }
}
