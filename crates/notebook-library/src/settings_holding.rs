use notebook_model::Time;
use notebook_settings::{SettingChange, Settings, SettingsDeviceFacts};

use crate::OpenLibrary;

impl OpenLibrary {
    /// Holds the settings the library file holds, made from its rows as read when it opened, or from none when that
    /// read is not taken in, with the device's facts.
    pub fn hold_settings(&mut self, device_facts: SettingsDeviceFacts) {
        let stored = self.stored_settings.take().unwrap_or_default();
        self.settings = Some(Settings::from_stored(stored, device_facts));
    }

    /// The settings the library holds, once [`OpenLibrary::hold_settings`] made them.
    #[must_use]
    pub const fn settings(&self) -> Option<&Settings> {
        self.settings.as_ref()
    }

    /// Takes in what the platform's own switch for corrected words says now.
    pub const fn follow_platform_replacing_misspelled_words(&mut self, replaces: bool) {
        if let Some(settings) = self.settings.as_mut() {
            settings.follow_platform_replacing_misspelled_words(replaces);
        }
    }

    /// Takes in what the platform's own switch for capitals says now.
    pub const fn follow_platform_capitalizing_sentences(&mut self, capitalizes: bool) {
        if let Some(settings) = self.settings.as_mut() {
            settings.follow_platform_capitalizing_sentences(capitalizes);
        }
    }

    /// Makes one change of the settings at `time`. The rows a settled change writes are saved a short delay after, as
    /// an edit is; no change is an undo step. Does nothing before [`OpenLibrary::hold_settings`].
    pub fn change_setting(&mut self, change: SettingChange, time: Time) {
        let Some(settings) = self.settings.as_mut() else {
            return;
        };
        let writes = settings.change(change, time);
        if !writes.is_empty() {
            self.saving.keep_setting_writes(writes, time);
        }
    }
}
