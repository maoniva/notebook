use crate::database::{Database, Value};
use crate::error::StoreError;
use crate::requests::SavedWindowPlace;
use crate::rows::{bad_row, integer, number_value, optional_integer};

pub fn read_window_place(
    database: &mut impl Database,
) -> Result<Option<SavedWindowPlace>, StoreError> {
    let rows = database.run(
        "SELECT width, height, x, y, maximised FROM saved_window_places WHERE window_place_row = 1",
        &[],
    )?;
    let Some(row) = rows.first() else {
        return Ok(None);
    };
    let whole = |column| {
        let value = integer(row, column)?;
        u32::try_from(value).map_err(|_| bad_row(format!("the window's size {value} is out of range")))
    };
    let position_part = |column| {
        optional_integer(row, column)?
            .map(|value| {
                i32::try_from(value)
                    .map_err(|_| bad_row(format!("the window's position {value} is out of range")))
            })
            .transpose()
    };
    Ok(Some(SavedWindowPlace {
        width: whole(0)?,
        height: whole(1)?,
        position: position_part(2)?.zip(position_part(3)?),
        maximised: integer(row, 4)? == 1,
    }))
}

pub fn save_window_place(
    database: &mut impl Database,
    place: &SavedWindowPlace,
) -> Result<(), StoreError> {
    let (x, y) = place.position.map_or((Value::Null, Value::Null), |(x, y)| {
        (number_value(x), number_value(y))
    });
    database.run(
        "INSERT OR REPLACE INTO saved_window_places (window_place_row, width, height, x, y, maximised) \
         VALUES (1, :width, :height, :x, :y, :maximised)",
        &[
            (":width", number_value(place.width)),
            (":height", number_value(place.height)),
            (":x", x),
            (":y", y),
            (":maximised", number_value(place.maximised)),
        ],
    )?;
    Ok(())
}
