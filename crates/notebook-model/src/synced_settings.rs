use crate::Time;

/// How many bytes the name of a settings platform holds at most.
pub const LONGEST_SETTINGS_PLATFORM: usize = 16;

/// Whether `platform` is one a record's reader takes: at most [`LONGEST_SETTINGS_PLATFORM`] of `a` to `z` and `0` to
/// `9`. Empty is too, for a value that goes to every device.
#[must_use]
pub const fn is_readable_settings_platform(platform: &str) -> bool {
    let bytes = platform.as_bytes();
    let mut place = 0;
    while place < bytes.len() {
        if !(bytes[place].is_ascii_lowercase() || bytes[place].is_ascii_digit()) {
            return false;
        }
        place += 1;
    }
    bytes.len() <= LONGEST_SETTINGS_PLATFORM
}

/// The value of a setting as storage and a record hold it: a whole number or text, and nothing else.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum SettingValue {
    /// A whole number, such as a size in pixels or an amount in ten-thousandths.
    Number(i64),
    /// Text, such as the name of a choice or a date pattern.
    Text(String),
}

/// One synced value of one holder: a row of `synced_settings` without its holder, and an entry of a record.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct SyncedEntry {
    /// The setting's name, kept as it came even when this build does not know it.
    pub setting: String,
    /// The settings platform the value travels under, or empty for a value that goes to every device.
    pub platform: String,
    /// The value, or none for a value that was cleared.
    pub value: Option<SettingValue>,
    /// When the value was last set or cleared, which the merge compares.
    pub changed: Time,
}

/// The synced entries of one holder, in their canonical order: by their setting's name's bytes, then their
/// platform's, each pair once.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct SyncedSettings {
    entries: Vec<SyncedEntry>,
}

impl SyncedSettings {
    /// Puts entries into their canonical order. Of two of one setting's name and platform, the one given last is kept.
    #[must_use]
    pub fn from_entries(entries: Vec<SyncedEntry>) -> Self {
        let mut settings = Self::default();
        for entry in entries {
            settings.put(entry);
        }
        settings
    }

    /// The entries, in their canonical order.
    #[must_use]
    pub fn entries(&self) -> &[SyncedEntry] {
        &self.entries
    }

    /// The entry of a setting's name and a platform, if there is one.
    #[must_use]
    pub fn entry(&self, setting: &str, platform: &str) -> Option<&SyncedEntry> {
        self.position(setting, platform)
            .ok()
            .map(|index| &self.entries[index])
    }

    /// Puts an entry in its place, replacing the one of its setting's name and platform.
    pub fn put(&mut self, entry: SyncedEntry) {
        match self.position(&entry.setting, &entry.platform) {
            Ok(index) => self.entries[index] = entry,
            Err(index) => self.entries.insert(index, entry),
        }
    }

    fn position(&self, setting: &str, platform: &str) -> Result<usize, usize> {
        self.entries.binary_search_by(|entry| {
            (entry.setting.as_bytes(), entry.platform.as_bytes())
                .cmp(&(setting.as_bytes(), platform.as_bytes()))
        })
    }
}
