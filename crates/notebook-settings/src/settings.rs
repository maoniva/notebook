use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use notebook_model::{
    DeviceSettingRow, DeviceSettingWrite, KeptOnDeviceWrite, NotebookId, SettingValue,
    SettingWrites, SettingsHolder, StoredSettings, SyncedEntry, SyncedSettingRow, SyncedSettings,
    Time,
};

use crate::declared::{
    APPEARANCE_MODE, BLOCK_SPACING, CAPITALIZE_SENTENCES, CHECK_SPELLING, CORRECT_SPELLING,
    FIRST_LINE_INDENT, FONT, FONT_WEIGHT, LINE_HEIGHT, LIST_ITEM_SPACING, NOTE_DATE_FORMAT,
    NOTE_DATE_OPACITY, NOTE_DATE_SHOWN, NOTE_DATE_SIZE, NOTE_DATE_SPACE_BELOW,
    NOTE_SEPARATOR_OPACITY, NOTE_SEPARATOR_WIDTH, NOTE_SPACING, Reach, SIDE_MARGIN, Setting,
    TEXT_SIZE, TEXT_WIDTH, appearance_setting_named,
};
use crate::in_effect::{
    APPEARANCE_MODE_CHOICES, CapitalsInEffect, FONT_CHOICES, NOTE_DATE_SHOWN_CHOICES,
    SettingsInEffect, SpellingInEffect, choice_named,
};
use crate::reading::{date_pattern_in_range, read_into_range};
use crate::settings_platform::SettingsDeviceFacts;

const LEAST_STEP_AFTER_REPLACED: Duration = Duration::from_millis(1);

/// One change to the settings, as an action gives it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SettingChange {
    /// Sets a holder's value. A change that is not settled, such as a slider's while it is dragged, is held and
    /// read first, and writes nothing.
    Set {
        /// What the value belongs to.
        holder: SettingsHolder,
        /// The setting.
        setting: &'static Setting,
        /// The value.
        value: SettingValue,
        /// Whether the change is saved.
        settled: bool,
    },
    /// Clears a holder's value, so that the next step of the lookup gives it.
    Clear {
        /// What the value belonged to.
        holder: SettingsHolder,
        /// The setting.
        setting: &'static Setting,
    },
    /// Clears the library's value of every setting of the Appearance panel: the synced ones under no platform and
    /// under this device's settings platform, and the device ones. A notebook's values and the flags stay.
    ResetAppearance,
    /// Keeps a setting on this device, copying into a device value of each holder that may hold the setting, as
    /// stored so that a value from a newer build survives, its stored synced value that the lookup reads for this
    /// device: the one under no platform, or under this device's settings platform for a setting of the reach each
    /// platform. A holder with no such value loses any device value it had. Lifting the flag removes the setting's
    /// device values. A change not settled stays held and read first. A setting of the reach this device is never
    /// kept.
    KeepOnThisDevice {
        /// The setting.
        setting: &'static Setting,
        /// Whether it is kept on this device from now on.
        kept: bool,
    },
}

/// Every value of the settings a library file holds, with the changes not yet settled, and the device's facts.
#[derive(Clone, Debug)]
pub struct Settings {
    device_facts: SettingsDeviceFacts,
    synced: BTreeMap<SettingsHolder, SyncedSettings>,
    device: BTreeMap<SettingsHolder, BTreeMap<String, SettingValue>>,
    kept_on_device: BTreeSet<String>,
    unsettled: BTreeMap<(SettingsHolder, &'static str), SettingValue>,
}

impl Settings {
    /// Takes every row of a library file's settings, as read at launch.
    #[must_use]
    pub fn from_stored(stored: StoredSettings, device_facts: SettingsDeviceFacts) -> Self {
        let mut synced_entries: BTreeMap<SettingsHolder, Vec<SyncedEntry>> = BTreeMap::new();
        for row in stored.synced {
            synced_entries
                .entry(row.holder)
                .or_default()
                .push(row.entry);
        }
        let mut device: BTreeMap<SettingsHolder, BTreeMap<String, SettingValue>> = BTreeMap::new();
        for row in stored.device {
            device
                .entry(row.holder)
                .or_default()
                .insert(row.setting, row.value);
        }
        Self {
            device_facts,
            synced: synced_entries
                .into_iter()
                .map(|(holder, entries)| (holder, SyncedSettings::from_entries(entries)))
                .collect(),
            device,
            kept_on_device: stored.kept_on_device.into_iter().collect(),
            unsettled: BTreeMap::new(),
        }
    }

    /// Every setting of the Appearance panel in effect in a notebook: the notebook's value, else the library's, else
    /// the default, read into its range.
    #[must_use]
    pub fn in_effect(&self, notebook: NotebookId) -> SettingsInEffect {
        self.in_effect_in(Some(notebook))
    }

    /// Whether `holder` holds a value of `setting` of its own, stored or as a change not settled holds it, which the
    /// lookup reads before the next step's.
    #[must_use]
    pub fn holds_value(&self, holder: SettingsHolder, setting: &Setting) -> bool {
        may_hold(holder, setting) && self.holder_value(holder, setting).is_some()
    }

    /// Every setting of the Appearance panel in effect in a notebook, as [`Settings::in_effect`] gives them, or where
    /// no notebook is open yet: the library's value, else the default, read into its range.
    #[must_use]
    pub fn in_effect_in(&self, notebook: Option<NotebookId>) -> SettingsInEffect {
        let value = |setting: &Setting| self.value_in_effect(notebook, setting);
        let number = |setting: &Setting| match value(setting) {
            SettingValue::Number(number) => number,
            SettingValue::Text(_) => 0,
        };
        let text = |setting: &Setting| match value(setting) {
            SettingValue::Text(text) => text,
            SettingValue::Number(_) => String::new(),
        };
        SettingsInEffect {
            appearance_mode: choice_named(&APPEARANCE_MODE_CHOICES, &text(&APPEARANCE_MODE)),
            font: choice_named(&FONT_CHOICES, &text(&FONT)),
            font_weight: whole(number(&FONT_WEIGHT)),
            text_size: whole(number(&TEXT_SIZE)),
            line_height: whole(number(&LINE_HEIGHT)),
            text_width: whole(number(&TEXT_WIDTH)),
            side_margin: whole(number(&SIDE_MARGIN)),
            block_spacing: whole(number(&BLOCK_SPACING)),
            first_line_indent: whole(number(&FIRST_LINE_INDENT)),
            list_item_spacing: whole(number(&LIST_ITEM_SPACING)),
            note_spacing: whole(number(&NOTE_SPACING)),
            note_separator_opacity: whole(number(&NOTE_SEPARATOR_OPACITY)),
            note_separator_width: whole(number(&NOTE_SEPARATOR_WIDTH)),
            note_date_shown: choice_named(&NOTE_DATE_SHOWN_CHOICES, &text(&NOTE_DATE_SHOWN)),
            note_date_format: date_pattern_in_range(&text(&NOTE_DATE_FORMAT)),
            note_date_opacity: whole(number(&NOTE_DATE_OPACITY)),
            note_date_size: whole(number(&NOTE_DATE_SIZE)),
            note_date_space_below: whole(number(&NOTE_DATE_SPACE_BELOW)),
        }
    }

    /// One setting's value in effect, whether or not it is one of the Appearance panel's, in a notebook or where none
    /// is open yet, by the lookup of [`Settings::in_effect_in`].
    #[must_use]
    pub fn value_in_effect(&self, notebook: Option<NotebookId>, setting: &Setting) -> SettingValue {
        let notebook_value = notebook
            .and_then(|notebook| self.holder_value(SettingsHolder::Notebook(notebook), setting));
        let found = notebook_value
            .filter(|_| setting.notebook_may_hold())
            .or_else(|| self.holder_value(SettingsHolder::Library, setting));
        read_into_range(setting, found, &self.device_facts)
    }

    /// The two switches of spelling in effect on this device: each the library's value, else its default.
    #[must_use]
    pub fn spelling_in_effect(&self) -> SpellingInEffect {
        SpellingInEffect {
            check_spelling: self.setting_is_on(&CHECK_SPELLING),
            correct_spelling: self.setting_is_on(&CORRECT_SPELLING),
        }
    }

    /// The switch of capitals in effect on this device: the library's value, else the platform's own switch.
    #[must_use]
    pub fn capitals_in_effect(&self) -> CapitalsInEffect {
        let on = self.setting_is_on(&CAPITALIZE_SENTENCES);
        if self.library_value(&CAPITALIZE_SENTENCES).is_some() {
            CapitalsInEffect::Chosen { on }
        } else {
            CapitalsInEffect::PlatformsOwn { on }
        }
    }

    /// Whether a setting whose value is 1 for on and 0 for off is on, by the library's value, else its default.
    #[must_use]
    pub fn setting_is_on(&self, setting: &Setting) -> bool {
        self.value_in_effect(None, setting) == SettingValue::Number(1)
    }

    /// Takes in what the platform's own switch for corrected words says now, which `correct_spelling` follows until a
    /// person chooses.
    pub const fn follow_platform_replacing_misspelled_words(&mut self, replaces: bool) {
        self.device_facts.replaces_misspelled_words = replaces;
    }

    /// Takes in what the platform's own switch for capitals says now, which `capitalize_sentences` follows until a
    /// person chooses.
    pub const fn follow_platform_capitalizing_sentences(&mut self, capitalizes: bool) {
        self.device_facts.capitalizes_sentences = capitalizes;
    }

    /// The default on this device of every setting of the Appearance panel, which the library's values are once none is
    /// stored.
    #[must_use]
    pub fn defaults(&self) -> SettingsInEffect {
        Self::from_stored(StoredSettings::default(), self.device_facts).in_effect_in(None)
    }

    /// The library's own value, as stored or as a change not settled holds it, which the settings pane shows and
    /// writes.
    #[must_use]
    pub fn library_value(&self, setting: &Setting) -> Option<SettingValue> {
        self.holder_value(SettingsHolder::Library, setting).cloned()
    }

    /// Makes one change at the time given, and says what to write: nothing for a change that is not settled, or
    /// that leaves every stored value as it was.
    pub fn change(&mut self, change: SettingChange, time: Time) -> SettingWrites {
        match change {
            SettingChange::Set {
                holder,
                setting,
                value,
                settled,
            } => {
                if !may_hold(holder, setting) {
                    return SettingWrites::default();
                }
                if !settled {
                    self.unsettled.insert((holder, setting.name()), value);
                    return SettingWrites::default();
                }
                self.unsettled.remove(&(holder, setting.name()));
                self.write_value(holder, setting, Some(value), time)
            }
            SettingChange::Clear { holder, setting } => {
                if !may_hold(holder, setting) {
                    return SettingWrites::default();
                }
                self.unsettled.remove(&(holder, setting.name()));
                self.write_value(holder, setting, None, time)
            }
            SettingChange::ResetAppearance => self.reset_appearance(time),
            SettingChange::KeepOnThisDevice { setting, kept } => {
                if setting.reach() == Reach::ThisDevice
                    || self.kept_on_device.contains(setting.name()) == kept
                {
                    return SettingWrites::default();
                }
                if kept {
                    self.keep_on_this_device(setting)
                } else {
                    self.lift_kept_on_this_device(setting)
                }
            }
        }
    }

    /// Takes in every synced entry of a holder, as storage wrote them from another device, in place of all those it
    /// held: entries given are the holder's whole list, every platform's among them, not only the ones that changed.
    pub fn take_remote(&mut self, holder: SettingsHolder, entries: SyncedSettings) {
        self.synced.insert(holder, entries);
    }

    /// Drops every value of a holder, settled or not, as a deleted notebook's rows go with it.
    pub fn drop_values_of(&mut self, holder: SettingsHolder) {
        self.synced.remove(&holder);
        self.device.remove(&holder);
        self.unsettled.retain(|(held, _), _| *held != holder);
    }

    fn holder_value(&self, holder: SettingsHolder, setting: &Setting) -> Option<&SettingValue> {
        self.unsettled
            .get(&(holder, setting.name()))
            .or_else(|| self.stored_value(holder, setting))
    }

    fn stored_value(&self, holder: SettingsHolder, setting: &Setting) -> Option<&SettingValue> {
        if self.on_this_device_alone(setting) {
            self.device_value(holder, setting.name())
        } else {
            self.synced_entry(holder, setting)?.value.as_ref()
        }
    }

    fn on_this_device_alone(&self, setting: &Setting) -> bool {
        setting.reach() == Reach::ThisDevice || self.kept_on_device.contains(setting.name())
    }

    fn device_value(&self, holder: SettingsHolder, name: &str) -> Option<&SettingValue> {
        self.device.get(&holder)?.get(name)
    }

    fn synced_entry(&self, holder: SettingsHolder, setting: &Setting) -> Option<&SyncedEntry> {
        self.synced
            .get(&holder)?
            .entry(setting.name(), self.synced_platform(setting))
    }

    const fn synced_platform(&self, setting: &Setting) -> &'static str {
        match setting.reach() {
            Reach::EachPlatform => self.device_facts.settings_platform.stored_name(),
            Reach::EveryDevice | Reach::ThisDevice => "",
        }
    }

    fn write_value(
        &mut self,
        holder: SettingsHolder,
        setting: &Setting,
        value: Option<SettingValue>,
        time: Time,
    ) -> SettingWrites {
        if self.stored_value(holder, setting) == value.as_ref() {
            return SettingWrites::default();
        }
        let mut writes = SettingWrites::default();
        if self.on_this_device_alone(setting) {
            writes
                .device
                .push(self.write_device_value(holder, setting.name(), value));
        } else {
            let replaced = self
                .synced_entry(holder, setting)
                .map(|entry| entry.changed);
            let entry = SyncedEntry {
                setting: setting.name().to_owned(),
                platform: self.synced_platform(setting).to_owned(),
                value,
                changed: changed_time(time, replaced),
            };
            writes.synced.push(self.write_synced_entry(holder, entry));
        }
        writes
    }

    fn write_device_value(
        &mut self,
        holder: SettingsHolder,
        name: &str,
        value: Option<SettingValue>,
    ) -> DeviceSettingWrite {
        if let Some(value) = value {
            self.device
                .entry(holder)
                .or_default()
                .insert(name.to_owned(), value.clone());
            DeviceSettingWrite::Put(DeviceSettingRow {
                holder,
                setting: name.to_owned(),
                value,
            })
        } else {
            if let Some(values) = self.device.get_mut(&holder) {
                values.remove(name);
            }
            DeviceSettingWrite::Remove {
                holder,
                setting: name.to_owned(),
            }
        }
    }

    fn write_synced_entry(
        &mut self,
        holder: SettingsHolder,
        entry: SyncedEntry,
    ) -> SyncedSettingRow {
        self.synced.entry(holder).or_default().put(entry.clone());
        SyncedSettingRow { holder, entry }
    }

    fn reset_appearance(&mut self, time: Time) -> SettingWrites {
        self.unsettled
            .retain(|(holder, _), _| *holder != SettingsHolder::Library);
        let mut writes = SettingWrites::default();
        let cleared: Vec<SyncedEntry> = self
            .synced
            .get(&SettingsHolder::Library)
            .map(|library| {
                library
                    .entries()
                    .iter()
                    .filter(|entry| entry.value.is_some() && self.is_reset_by_appearance(entry))
                    .map(|entry| SyncedEntry {
                        value: None,
                        changed: changed_time(time, Some(entry.changed)),
                        ..entry.clone()
                    })
                    .collect()
            })
            .unwrap_or_default();
        for entry in cleared {
            writes
                .synced
                .push(self.write_synced_entry(SettingsHolder::Library, entry));
        }
        let removed: Vec<String> = self
            .device
            .get(&SettingsHolder::Library)
            .map(|values| {
                values
                    .keys()
                    .filter(|name| appearance_setting_named(name).is_some())
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();
        for name in removed {
            writes
                .device
                .push(self.write_device_value(SettingsHolder::Library, &name, None));
        }
        writes
    }

    fn is_reset_by_appearance(&self, entry: &SyncedEntry) -> bool {
        appearance_setting_named(&entry.setting).is_some()
            && (entry.platform.is_empty()
                || self
                    .device_facts
                    .settings_platform
                    .is_named(&entry.platform))
    }

    fn keep_on_this_device(&mut self, setting: &Setting) -> SettingWrites {
        let holders: BTreeSet<SettingsHolder> = self
            .synced
            .keys()
            .chain(self.device.keys())
            .copied()
            .filter(|&holder| may_hold(holder, setting))
            .collect();
        let mut writes = SettingWrites::default();
        for holder in holders {
            let synced_value = self
                .synced_entry(holder, setting)
                .and_then(|entry| entry.value.clone());
            if synced_value.is_some() || self.device_value(holder, setting.name()).is_some() {
                writes
                    .device
                    .push(self.write_device_value(holder, setting.name(), synced_value));
            }
        }
        self.kept_on_device.insert(setting.name().to_owned());
        writes.kept_on_device.push(KeptOnDeviceWrite {
            setting: setting.name().to_owned(),
            kept: true,
        });
        writes
    }

    fn lift_kept_on_this_device(&mut self, setting: &Setting) -> SettingWrites {
        let holders: Vec<SettingsHolder> = self
            .device
            .iter()
            .filter(|(_, values)| values.contains_key(setting.name()))
            .map(|(&holder, _)| holder)
            .collect();
        let mut writes = SettingWrites::default();
        for holder in holders {
            writes
                .device
                .push(self.write_device_value(holder, setting.name(), None));
        }
        self.kept_on_device.remove(setting.name());
        writes.kept_on_device.push(KeptOnDeviceWrite {
            setting: setting.name().to_owned(),
            kept: false,
        });
        writes
    }
}

fn may_hold(holder: SettingsHolder, setting: &Setting) -> bool {
    holder == SettingsHolder::Library || setting.notebook_may_hold()
}

fn changed_time(time: Time, replaced: Option<Time>) -> Time {
    replaced.map_or(time, |replaced| {
        time.max(replaced.after(LEAST_STEP_AFTER_REPLACED))
    })
}

fn whole<T: TryFrom<i64> + Default>(number: i64) -> T {
    T::try_from(number).unwrap_or_default()
}
