use std::collections::BTreeMap;

use notebook_model::{
    DeviceSettingWrite, KeptOnDeviceWrite, SettingWrites, SettingsHolder, StoredSettings,
    SyncedSettingRow, SyncedSettings, Time,
};

use super::Saving;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
enum SettingRowKey {
    Synced {
        holder: SettingsHolder,
        setting: String,
        platform: String,
    },
    Device {
        holder: SettingsHolder,
        setting: String,
    },
    KeptOnDevice {
        setting: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum SettingRowWrite {
    Synced(SyncedSettingRow),
    Device(DeviceSettingWrite),
    KeptOnDevice(KeptOnDeviceWrite),
}

impl SettingRowKey {
    const fn holder(&self) -> Option<SettingsHolder> {
        match self {
            Self::Synced { holder, .. } | Self::Device { holder, .. } => Some(*holder),
            Self::KeptOnDevice { .. } => None,
        }
    }
}

impl SettingRowWrite {
    fn key(&self) -> SettingRowKey {
        match self {
            Self::Synced(row) => SettingRowKey::Synced {
                holder: row.holder,
                setting: row.entry.setting.clone(),
                platform: row.entry.platform.clone(),
            },
            Self::Device(DeviceSettingWrite::Put(row)) => SettingRowKey::Device {
                holder: row.holder,
                setting: row.setting.clone(),
            },
            Self::Device(DeviceSettingWrite::Remove { holder, setting }) => SettingRowKey::Device {
                holder: *holder,
                setting: setting.clone(),
            },
            Self::KeptOnDevice(write) => SettingRowKey::KeptOnDevice {
                setting: write.setting.clone(),
            },
        }
    }

    const fn removes_the_row(&self) -> bool {
        matches!(
            self,
            Self::Device(DeviceSettingWrite::Remove { .. })
                | Self::KeptOnDevice(KeptOnDeviceWrite { kept: false, .. })
        )
    }
}

/// Writes to the rows of the settings' tables, the last write of each row kept: what is unsaved, what a save sent,
/// or, as the writes that would make them, the rows the library file holds.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SettingRows {
    writes: BTreeMap<SettingRowKey, SettingRowWrite>,
}

impl SettingRows {
    pub fn stored(stored: &StoredSettings) -> Self {
        let mut rows = Self::default();
        rows.add(SettingWrites {
            synced: stored.synced.clone(),
            device: stored
                .device
                .iter()
                .cloned()
                .map(DeviceSettingWrite::Put)
                .collect(),
            kept_on_device: stored
                .kept_on_device
                .iter()
                .map(|setting| KeptOnDeviceWrite {
                    setting: setting.clone(),
                    kept: true,
                })
                .collect(),
        });
        rows
    }

    pub fn add(&mut self, writes: SettingWrites) {
        let SettingWrites {
            synced,
            device,
            kept_on_device,
        } = writes;
        let all = synced
            .into_iter()
            .map(SettingRowWrite::Synced)
            .chain(device.into_iter().map(SettingRowWrite::Device))
            .chain(
                kept_on_device
                    .into_iter()
                    .map(SettingRowWrite::KeptOnDevice),
            );
        for write in all {
            self.writes.insert(write.key(), write);
        }
    }

    /// Whether it holds a write to a synced value of `holder`.
    pub fn holds_synced_of(&self, holder: SettingsHolder) -> bool {
        self.writes
            .keys()
            .any(|key| matches!(key, SettingRowKey::Synced { holder: held, .. } if *held == holder))
    }

    fn put_every_synced_of(&mut self, holder: SettingsHolder, stored: &SyncedSettings) {
        self.writes.retain(
            |key, _| !matches!(key, SettingRowKey::Synced { holder: held, .. } if *held == holder),
        );
        self.add(SettingWrites {
            synced: stored
                .entries()
                .iter()
                .map(|entry| SyncedSettingRow {
                    holder,
                    entry: entry.clone(),
                })
                .collect(),
            ..SettingWrites::default()
        });
    }

    fn drop_every_row_of(&mut self, holder: SettingsHolder) {
        self.writes.retain(|key, _| key.holder() != Some(holder));
    }

    pub fn is_empty(&self) -> bool {
        self.writes.is_empty()
    }

    /// Takes in `newer`, whose writes replace these of the same rows.
    pub fn put_under(&mut self, newer: Self) {
        self.writes.extend(newer.writes);
    }

    /// Leaves out every write of a row `newer` writes too.
    pub fn forget_what_is_in(&mut self, newer: &Self) {
        self.writes.retain(|key, _| !newer.writes.contains_key(key));
    }

    /// Leaves out every write that would leave a row of `saved` as it is, and every removal of a row `saved` does
    /// not hold.
    pub fn without_writes_that_change_nothing_in(mut self, saved: &Self) -> Self {
        self.writes.retain(|key, write| {
            saved.writes.get(key).map_or_else(
                || !write.removes_the_row(),
                |saved_write| saved_write != write,
            )
        });
        self
    }

    pub fn into_writes(self) -> SettingWrites {
        let mut writes = SettingWrites::default();
        for write in self.writes.into_values() {
            match write {
                SettingRowWrite::Synced(row) => writes.synced.push(row),
                SettingRowWrite::Device(write) => writes.device.push(write),
                SettingRowWrite::KeptOnDevice(write) => writes.kept_on_device.push(write),
            }
        }
        writes
    }
}

impl Saving {
    /// Takes in the rows of the settings' tables the library file holds, as read when it opened.
    pub fn take_in_saved_settings(&mut self, stored: &StoredSettings) {
        self.saved_settings = SettingRows::stored(stored);
    }

    /// Takes in every synced value of `holder` the library file holds, as a remote change wrote them.
    pub fn take_in_remote_settings(&mut self, holder: SettingsHolder, stored: &SyncedSettings) {
        self.saved_settings.put_every_synced_of(holder, stored);
    }

    /// Forgets every row of `holder`, saved, sent or unsaved, as a deleted notebook's rows go with it.
    pub fn drop_settings_of(&mut self, holder: SettingsHolder) {
        self.saved_settings.drop_every_row_of(holder);
        self.unsaved_settings.drop_every_row_of(holder);
        for (_, sent) in &mut self.sent {
            sent.settings.drop_every_row_of(holder);
        }
    }

    /// Whether a synced value of `holder` is unsaved, or sent and not answered yet.
    pub fn holds_synced_setting_of(&self, holder: SettingsHolder) -> bool {
        self.unsaved_settings.holds_synced_of(holder)
            || (self.sent.iter()).any(|(_, sent)| sent.settings.holds_synced_of(holder))
    }

    /// Marks the rows a settled change of the settings wrote at `time` unsaved, to be saved a short delay after, as
    /// an edit is.
    pub fn keep_setting_writes(&mut self, writes: SettingWrites, time: Time) {
        self.unsaved_settings.add(writes);
        self.last_setting_change = Some(time);
    }
}
