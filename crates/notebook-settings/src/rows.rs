use notebook_model::{NotebookId, SettingValue, SyncedEntry};

/// What a setting's value belongs to: the library, or one notebook in place of the library.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SettingsHolder {
    /// The library's own value, which every notebook with none of its own follows.
    Library,
    /// One notebook's value.
    Notebook(NotebookId),
}

/// The name a host gives for the platform its values of the reach each platform travel under, such as `macos`.
///
/// No shared code compares it with a literal: a stored row's platform stays text, any platform's, and is compared
/// with this device's through `is_named`, or found by this platform's stored name.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SettingsPlatform(&'static str);

impl SettingsPlatform {
    /// The settings platform of a host, by the name it gives, which is never empty: empty is the stored platform of a
    /// value that goes to every device.
    ///
    /// # Panics
    ///
    /// When the name is empty.
    #[must_use]
    pub const fn new(name: &'static str) -> Self {
        assert!(!name.is_empty(), "a settings platform has a name");
        Self(name)
    }

    /// Whether a stored row's platform is this one.
    #[must_use]
    pub fn is_named(&self, stored_platform: &str) -> bool {
        self.0 == stored_platform
    }

    pub(crate) const fn stored_name(self) -> &'static str {
        self.0
    }
}

/// What the host says of the device: the settings platform and the defaults that differ by platform.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SettingsDeviceFacts {
    /// The platform its values of the reach each platform travel under.
    pub settings_platform: SettingsPlatform,
    /// The text size's default, in whole pixels.
    pub body_text_size: u16,
}

/// A row of `synced_settings`: one holder's synced value of one setting.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct SyncedSettingRow {
    /// What the value belongs to.
    pub holder: SettingsHolder,
    /// The name, the platform, the value or none, and when it changed.
    pub entry: SyncedEntry,
}

/// A row of `device_settings`: one holder's value of one setting on this device alone.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct DeviceSettingRow {
    /// What the value belongs to.
    pub holder: SettingsHolder,
    /// The setting's name, kept as it came even when this build does not know it.
    pub setting: String,
    /// The value.
    pub value: SettingValue,
}

/// Every row of the three tables of settings in a library file, as read at launch, a notebook named by its id.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StoredSettings {
    /// The rows of `synced_settings`.
    pub synced: Vec<SyncedSettingRow>,
    /// The rows of `device_settings`.
    pub device: Vec<DeviceSettingRow>,
    /// The rows of `settings_kept_on_device`: the name of each setting kept on this device.
    pub kept_on_device: Vec<String>,
}

/// A write to `device_settings`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum DeviceSettingWrite {
    /// Puts a holder's value of a setting in place of the one there.
    Put(DeviceSettingRow),
    /// Removes a holder's value of a setting.
    Remove {
        /// What the value belonged to.
        holder: SettingsHolder,
        /// The setting's name.
        setting: String,
    },
}

/// A write to `settings_kept_on_device`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct KeptOnDeviceWrite {
    /// The setting's name.
    pub setting: String,
    /// Whether the setting is kept on this device from now on: a row put, or a row removed.
    pub kept: bool,
}

/// The rows a settled change writes, in the order of their holder and then their name: nothing for a change that
/// is not settled or that changes no stored value.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SettingWrites {
    /// Entries put into `synced_settings`, each in place of the one of its holder, name and platform.
    pub synced: Vec<SyncedSettingRow>,
    /// Writes to `device_settings`.
    pub device: Vec<DeviceSettingWrite>,
    /// Writes to `settings_kept_on_device`.
    pub kept_on_device: Vec<KeptOnDeviceWrite>,
}
