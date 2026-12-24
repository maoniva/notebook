use notebook_model::{
    DeviceSettingRow, DeviceSettingWrite, KeptOnDeviceWrite, NotebookId, SettingValue,
    SettingWrites, SettingsHolder, StoredSettings, SyncedEntry, SyncedSettingRow, SyncedSettings,
};

use crate::database::{Database, Row, Value};
use crate::error::StoreError;
use crate::rows::{bad_row, id_value, optional_id, text, time, time_value};

/// Every row of the three tables of settings, a notebook named by its id, each table with the library's rows first,
/// then each notebook's in the order the file made the notebooks, each holder's by name and then platform.
pub fn read_settings(database: &mut impl Database) -> Result<StoredSettings, StoreError> {
    let synced = database
        .run(
            "SELECT notebooks.id, setting, platform, value, changed FROM synced_settings \
             LEFT JOIN notebooks USING (notebook_row) \
             ORDER BY ifnull(synced_settings.notebook_row, 0), setting, platform",
            &[],
        )?
        .iter()
        .map(|row| {
            Ok(SyncedSettingRow {
                holder: holder(row, 0)?,
                entry: synced_entry(row, 1)?,
            })
        })
        .collect::<Result<_, StoreError>>()?;
    let device = database
        .run(
            "SELECT notebooks.id, setting, value FROM device_settings \
             LEFT JOIN notebooks USING (notebook_row) \
             ORDER BY ifnull(device_settings.notebook_row, 0), setting",
            &[],
        )?
        .iter()
        .map(|row| {
            let value = optional_setting_value(row, 2)?
                .ok_or_else(|| bad_row("a device value holds none"))?;
            Ok(DeviceSettingRow {
                holder: holder(row, 0)?,
                setting: text(row, 1)?.to_owned(),
                value,
            })
        })
        .collect::<Result<_, StoreError>>()?;
    let kept_on_device = database
        .run(
            "SELECT setting FROM settings_kept_on_device ORDER BY setting",
            &[],
        )?
        .iter()
        .map(|row| Ok(text(row, 0)?.to_owned()))
        .collect::<Result<_, StoreError>>()?;
    Ok(StoredSettings {
        synced,
        device,
        kept_on_device,
    })
}

/// Every synced value `holder` holds, none for a notebook the file does not hold.
pub fn read_synced_settings(
    database: &mut impl Database,
    holder: SettingsHolder,
) -> Result<SyncedSettings, StoreError> {
    let (source, values) = holder_source(holder);
    let entries = database
        .run(
            &format!(
                "SELECT setting, platform, value, changed FROM ({source}) AS holder \
                 JOIN synced_settings \
                 ON ifnull(synced_settings.notebook_row, 0) = ifnull(holder.notebook_row, 0)"
            ),
            &values,
        )?
        .iter()
        .map(|row| synced_entry(row, 0))
        .collect::<Result<_, StoreError>>()?;
    Ok(SyncedSettings::from_entries(entries))
}

/// Writes the synced values of `holder` that `settings` holds, and leaves those it does not hold as they are.
pub fn write_synced_settings(
    database: &mut impl Database,
    holder: SettingsHolder,
    settings: &SyncedSettings,
) -> Result<(), StoreError> {
    for entry in settings.entries() {
        put_synced(database, holder, entry)?;
    }
    Ok(())
}

/// Writes the rows a settled change wrote. A value of a notebook the file does not hold is not written.
pub fn write_settings(
    database: &mut impl Database,
    settings: &SettingWrites,
) -> Result<(), StoreError> {
    for row in &settings.synced {
        put_synced(database, row.holder, &row.entry)?;
    }
    for write in &settings.device {
        match write {
            DeviceSettingWrite::Put(row) => put_device(database, row)?,
            DeviceSettingWrite::Remove { holder, setting } => {
                remove_device(database, *holder, setting)?;
            }
        }
    }
    for write in &settings.kept_on_device {
        write_kept_on_device(database, write)?;
    }
    Ok(())
}

fn holder_source(holder: SettingsHolder) -> (&'static str, Vec<(&'static str, Value)>) {
    match holder {
        SettingsHolder::Library => ("SELECT NULL AS notebook_row", vec![]),
        SettingsHolder::Notebook(notebook) => (
            "SELECT notebook_row FROM notebooks WHERE id = :notebook",
            vec![(":notebook", id_value(notebook.id()))],
        ),
    }
}

fn put_synced(
    database: &mut impl Database,
    holder: SettingsHolder,
    entry: &SyncedEntry,
) -> Result<(), StoreError> {
    let (source, mut values) = holder_source(holder);
    values.extend([
        (":setting", Value::Text(entry.setting.clone())),
        (":platform", Value::Text(entry.platform.clone())),
        (
            ":value",
            stored_optional_setting_value(entry.value.as_ref()),
        ),
        (":changed", time_value(entry.changed)),
    ]);
    database.run(
        &format!(
            "INSERT INTO synced_settings (notebook_row, setting, platform, value, changed) \
             SELECT holder.notebook_row, :setting, :platform, :value, :changed \
             FROM ({source}) AS holder WHERE true \
             ON CONFLICT (ifnull(notebook_row, 0), setting, platform) \
             DO UPDATE SET value = excluded.value, changed = excluded.changed"
        ),
        &values,
    )?;
    Ok(())
}

fn put_device(database: &mut impl Database, row: &DeviceSettingRow) -> Result<(), StoreError> {
    let (source, mut values) = holder_source(row.holder);
    values.extend([
        (":setting", Value::Text(row.setting.clone())),
        (":value", stored_setting_value(&row.value)),
    ]);
    database.run(
        &format!(
            "INSERT INTO device_settings (notebook_row, setting, value) \
             SELECT holder.notebook_row, :setting, :value \
             FROM ({source}) AS holder WHERE true \
             ON CONFLICT (ifnull(notebook_row, 0), setting) DO UPDATE SET value = excluded.value"
        ),
        &values,
    )?;
    Ok(())
}

fn remove_device(
    database: &mut impl Database,
    holder: SettingsHolder,
    setting: &str,
) -> Result<(), StoreError> {
    let (source, mut values) = holder_source(holder);
    values.push((":setting", Value::Text(setting.to_owned())));
    database.run(
        &format!(
            "DELETE FROM device_settings WHERE setting = :setting \
             AND EXISTS (SELECT 1 FROM ({source}) AS holder \
                 WHERE holder.notebook_row IS device_settings.notebook_row)"
        ),
        &values,
    )?;
    Ok(())
}

fn write_kept_on_device(
    database: &mut impl Database,
    write: &KeptOnDeviceWrite,
) -> Result<(), StoreError> {
    let statement = if write.kept {
        "INSERT INTO settings_kept_on_device (setting) VALUES (:setting) ON CONFLICT DO NOTHING"
    } else {
        "DELETE FROM settings_kept_on_device WHERE setting = :setting"
    };
    database.run(
        statement,
        &[(":setting", Value::Text(write.setting.clone()))],
    )?;
    Ok(())
}

fn holder(row: &Row, column: usize) -> Result<SettingsHolder, StoreError> {
    Ok(
        optional_id(row, column)?.map_or(SettingsHolder::Library, |id| {
            SettingsHolder::Notebook(NotebookId::new(id))
        }),
    )
}

fn synced_entry(row: &Row, first_column: usize) -> Result<SyncedEntry, StoreError> {
    Ok(SyncedEntry {
        setting: text(row, first_column)?.to_owned(),
        platform: text(row, first_column + 1)?.to_owned(),
        value: optional_setting_value(row, first_column + 2)?,
        changed: time(row, first_column + 3)?,
    })
}

fn optional_setting_value(row: &Row, column: usize) -> Result<Option<SettingValue>, StoreError> {
    match row.get(column) {
        Some(Value::Null) => Ok(None),
        Some(Value::Integer(number)) => Ok(Some(SettingValue::Number(*number))),
        Some(Value::Text(text)) => Ok(Some(SettingValue::Text(text.clone()))),
        other => Err(bad_row(format!(
            "column {column} holds {other:?}, not a setting's value"
        ))),
    }
}

fn stored_setting_value(setting_value: &SettingValue) -> Value {
    match setting_value {
        SettingValue::Number(number) => Value::Integer(*number),
        SettingValue::Text(text) => Value::Text(text.clone()),
    }
}

fn stored_optional_setting_value(setting_value: Option<&SettingValue>) -> Value {
    setting_value.map_or(Value::Null, stored_setting_value)
}
