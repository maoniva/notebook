//! Which settings exist, each with its name, reach, default and range; the values a library file holds of them; the
//! lookup of each setting's value in effect in a notebook on this device, read into its range; and the rows a change
//! writes (`docs/design/settings.md`).
//!
//! Every value here is pure: no storage, no clock and no platform. A change is given its time, and the device's
//! facts come from the host.

mod declared;
mod in_effect;
mod reading;
mod settings;
mod settings_platform;

pub use declared::{
    APPEARANCE_MODE, APPEARANCE_SETTINGS, BLOCK_SPACING, CAPITALIZE_SENTENCES, CHECK_SPELLING,
    CORRECT_SPELLING, FIRST_LINE_INDENT, FONT, FONT_WEIGHT, LINE_HEIGHT, LIST_ITEM_SPACING,
    NOTE_DATE_FORMAT, NOTE_DATE_OPACITY, NOTE_DATE_SHOWN, NOTE_DATE_SIZE, NOTE_DATE_SPACE_BELOW,
    NOTE_SEPARATOR_OPACITY, NOTE_SEPARATOR_WIDTH, NOTE_SPACING, OFFERED_NOTE_DATE_PATTERNS, Reach,
    SIDE_MARGIN, Setting, TEXT_SIZE, TEXT_WIDTH, setting_named,
};
pub use in_effect::{
    APPEARANCE_MODE_CHOICES, AppearanceMode, CapitalsInEffect, FONT_CHOICES, Font,
    NOTE_DATE_SHOWN_CHOICES, NoteDateShown, SettingsInEffect, SpellingInEffect,
};
pub use notebook_model::{
    DeviceSettingRow, DeviceSettingWrite, KeptOnDeviceWrite, SettingWrites, SettingsHolder,
    StoredSettings, SyncedSettingRow,
};
pub use settings::{SettingChange, Settings};
pub use settings_platform::{SettingsDeviceFacts, SettingsPlatform};
