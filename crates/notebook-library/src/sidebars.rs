use notebook_store::SavedSidebars;

use crate::OpenLibrary;

impl OpenLibrary {
    /// The sidebars as the device last had them, which [`Self::open`] asked for right after opening the file,
    /// waiting for storage to answer; `None` when none are saved or storage failed.
    pub fn sidebars_at_open(&mut self) -> Option<SavedSidebars> {
        self.wait_for_replies();
        self.saving.saved_sidebars()
    }

    /// Notes the sidebars as they are now, to be saved with the next save when they differ from those saved.
    pub const fn keep_sidebars(&mut self, sidebars: SavedSidebars) {
        self.saving.keep_sidebars(sidebars);
    }
}
