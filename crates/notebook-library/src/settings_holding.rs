use notebook_model::{SettingsHolder, StoredSettings, Time};
use notebook_settings::{SettingChange, Settings, SettingsDeviceFacts};
use notebook_store::{Content, ContentId, RemoteChangeWritten};

use crate::OpenLibrary;

impl OpenLibrary {
    pub(crate) fn take_in_stored_settings(&mut self, stored: StoredSettings) {
        self.saving.take_in_saved_settings(&stored);
        self.stored_settings = Some(stored);
    }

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

    pub(crate) fn follow_remote_settings(&mut self, written: &RemoteChangeWritten) {
        for item in &written.written {
            let (holder, stored) = match (&item.id, &item.value) {
                (ContentId::LibrarySettings, Some(Content::LibrarySettings(settings))) => {
                    (SettingsHolder::Library, settings.clone())
                }
                (ContentId::Notebook(notebook), Some(Content::Notebook(synced))) => {
                    (SettingsHolder::Notebook(*notebook), synced.settings.clone())
                }
                (ContentId::Notebook(notebook), None) => {
                    self.drop_settings_of(SettingsHolder::Notebook(*notebook));
                    continue;
                }
                _ => continue,
            };
            self.saving.take_in_remote_settings(holder, &stored);
            if let Some(settings) = self.settings.as_mut() {
                settings.take_remote(holder, stored);
            }
        }
    }

    pub(crate) fn drop_settings_of(&mut self, holder: SettingsHolder) {
        self.saving.drop_settings_of(holder);
        if let Some(settings) = self.settings.as_mut() {
            settings.drop_values_of(holder);
        }
    }
}
