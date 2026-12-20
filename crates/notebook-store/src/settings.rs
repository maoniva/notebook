use notebook_model::{
    DeviceSettingRow, DeviceSettingWrite, KeptOnDeviceWrite, NotebookId, SettingValue,
    SettingWrites, SettingsHolder, StoredSettings, SyncedEntry, SyncedSettingRow,
};

use crate::database::{Database, Row, Value};
use crate::error::StoreError;
use crate::rows::{bad_row, id_value, optional_id, text, time, time_value};

/// Every row of the three tables of settings, a notebook named by its id, each table in the order of its holder,
/// the library first, then of its name and platform.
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
                entry: SyncedEntry {
                    setting: text(row, 1)?.to_owned(),
                    platform: text(row, 2)?.to_owned(),
                    value: optional_setting_value(row, 3)?,
                    changed: time(row, 4)?,
                },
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

/// Writes the rows a settled change wrote. A value of a notebook the file does not hold is not written.
pub fn write_settings(
    database: &mut impl Database,
    settings: &SettingWrites,
) -> Result<(), StoreError> {
    for row in &settings.synced {
        put_synced(database, row)?;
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

const HOLDER_ROW: &str = "(SELECT notebook_row FROM notebooks WHERE id = :notebook)";

fn holder_source(holder: SettingsHolder) -> (&'static str, Vec<(&'static str, Value)>) {
    match holder {
        SettingsHolder::Library => ("SELECT NULL AS notebook_row", vec![]),
        SettingsHolder::Notebook(notebook) => (
            "SELECT notebook_row FROM notebooks WHERE id = :notebook",
            vec![(":notebook", id_value(notebook.id()))],
        ),
    }
}

fn put_synced(database: &mut impl Database, row: &SyncedSettingRow) -> Result<(), StoreError> {
    let (source, mut values) = holder_source(row.holder);
    values.extend([
        (":setting", Value::Text(row.entry.setting.clone())),
        (":platform", Value::Text(row.entry.platform.clone())),
        (":value", optional_value(row.entry.value.as_ref())),
        (":changed", time_value(row.entry.changed)),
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
        (":value", value(&row.value)),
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
    let setting = (":setting", Value::Text(setting.to_owned()));
    match holder {
        SettingsHolder::Library => database.run(
            "DELETE FROM device_settings WHERE notebook_row IS NULL AND setting = :setting",
            &[setting],
        )?,
        SettingsHolder::Notebook(notebook) => database.run(
            &format!("DELETE FROM device_settings WHERE notebook_row = {HOLDER_ROW} AND setting = :setting"),
            &[(":notebook", id_value(notebook.id())), setting],
        )?,
    };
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

fn value(setting_value: &SettingValue) -> Value {
    match setting_value {
        SettingValue::Number(number) => Value::Integer(*number),
        SettingValue::Text(text) => Value::Text(text.clone()),
    }
}

fn optional_value(setting_value: Option<&SettingValue>) -> Value {
    setting_value.map_or(Value::Null, value)
}
