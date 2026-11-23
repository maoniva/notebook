use notebook_store::{SavedChoices, SavedSidebars};

use crate::OpenLibrary;

impl OpenLibrary {
    /// The sidebars as the device last had them, which [`Self::open`] asked for right after opening the file,
    /// waiting for storage to answer; none when none are saved or storage failed.
    pub fn sidebars_at_open(&mut self) -> SavedSidebars {
        self.wait_for_replies();
        self.saving.saved_sidebars()
    }

    /// Notes the sidebars as they are now, to be saved with the next save when they differ from those saved.
    pub const fn keep_sidebars(&mut self, sidebars: SavedSidebars) {
        self.saving.keep_sidebars(sidebars);
    }

    /// What the person chose in the sidebars on this device, which [`Self::open`] asked for right after opening the
    /// file, waiting for storage to answer; `None` when they never changed any of it or storage failed.
    pub fn choices_at_open(&mut self) -> Option<SavedChoices> {
        self.wait_for_replies();
        self.saving.saved_choices()
    }

    /// Notes whether the info sidebar's dates read as relative, to be saved with the next save, beside the other
    /// choices as they stand.
    pub const fn keep_dates_read_as_relative(&mut self, relative: bool) {
        let choices = self.saving.choices_to_keep();
        self.saving.keep_choices(SavedChoices {
            dates_read_as_relative: relative,
            ..choices
        });
    }
}
