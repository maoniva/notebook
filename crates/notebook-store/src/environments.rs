use crate::database::{Database, Value};
use crate::error::StoreError;
use crate::requests::FingerprintedTextLayoutEnvironment;
use crate::rows::{integer, number_value, time_value};
use notebook_model::Time;

const ENVIRONMENTS_KEPT: i64 = 4;

fn environment_values(
    environment: &FingerprintedTextLayoutEnvironment,
) -> Vec<(&'static str, Value)> {
    vec![
        (":text_width", number_value(environment.text_width)),
        (":text_size", number_value(environment.text_size)),
        (
            ":layout_fingerprint",
            Value::Bytes(environment.layout_fingerprint.to_vec()),
        ),
    ]
}

/// The row of `environment`, if the library file holds it.
pub fn find_environment(
    database: &mut impl Database,
    environment: &FingerprintedTextLayoutEnvironment,
) -> Result<Option<i64>, StoreError> {
    let rows = database.run(
        "SELECT environment_row FROM layout_environments \
         WHERE text_width = :text_width AND text_size = :text_size AND layout_fingerprint = :layout_fingerprint",
        &environment_values(environment),
    )?;
    rows.first().map(|row| integer(row, 0)).transpose()
}

/// The row of `environment`, added when it is missing and marked as used at `now`. When there are then more than
/// four, the one used longest ago is dropped with its heights.
pub fn use_environment(
    database: &mut impl Database,
    environment: &FingerprintedTextLayoutEnvironment,
    now: Time,
) -> Result<i64, StoreError> {
    let mut values = environment_values(environment);
    values.push((":now", time_value(now)));
    let rows = database.run(
        "INSERT INTO layout_environments (text_width, text_size, layout_fingerprint, last_used) \
         VALUES (:text_width, :text_size, :layout_fingerprint, :now) \
         ON CONFLICT (text_width, text_size, layout_fingerprint) DO UPDATE SET last_used = excluded.last_used \
         RETURNING environment_row",
        &values,
    )?;
    let environment_row = rows
        .first()
        .ok_or_else(|| StoreError::BadRow("adding an environment returned no row".to_owned()))
        .and_then(|row| integer(row, 0))?;
    drop_oldest_environment(database, environment_row)?;
    Ok(environment_row)
}

fn drop_oldest_environment(database: &mut impl Database, kept_row: i64) -> Result<(), StoreError> {
    let count = database.run("SELECT count(*) FROM layout_environments", &[])?;
    if count.first().map(|row| integer(row, 0)).transpose()? <= Some(ENVIRONMENTS_KEPT) {
        return Ok(());
    }
    let oldest = database.run(
        "SELECT environment_row FROM layout_environments WHERE environment_row <> :kept_row \
         ORDER BY last_used, environment_row LIMIT 1",
        &[(":kept_row", Value::Integer(kept_row))],
    )?;
    let Some(oldest_row) = oldest.first().map(|row| integer(row, 0)).transpose()? else {
        return Ok(());
    };
    let oldest_row = [(":oldest_row", Value::Integer(oldest_row))];
    database.run(
        "UPDATE saved_viewport_anchors SET height_above_in_note = NULL, environment_row = NULL \
         WHERE environment_row = :oldest_row",
        &oldest_row,
    )?;
    database.run(
        "DELETE FROM layout_environments WHERE environment_row = :oldest_row",
        &oldest_row,
    )?;
    Ok(())
}
