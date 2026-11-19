use geometry::Size;
use host_contract::{ScreenPosition, WindowPlace};

use crate::script::steps::{ReadStep, Step, app_area_size};
use crate::script::words::Values;

/// The steps about the window's place, read beside the others.
pub const WINDOW_STEPS: &[(&str, ReadStep)] = &[
    ("window placed", |values| {
        Ok(Step::PlaceWindow(window_place(values)?))
    }),
    ("expect window opens", read_expect_window_opens),
    ("expect saved window place", |values| {
        Ok(Step::ExpectSavedWindowPlace(Some(window_place(values)?)))
    }),
    ("expect no saved window place", |_| {
        Ok(Step::ExpectSavedWindowPlace(None))
    }),
];

fn read_expect_window_opens(values: &mut Values) -> Result<Step, String> {
    if values.next_is("where") {
        for word in ["where", "the", "host", "chooses"] {
            values.exactly(word)?;
        }
        return Ok(Step::ExpectWindowOpens(None));
    }
    Ok(Step::ExpectWindowOpens(Some(window_place(values)?)))
}

/// A window's place written as `<width> by <height>`, then optionally `at <x> <y>`, then optionally `maximised`.
fn window_place(values: &mut Values) -> Result<WindowPlace, String> {
    let size: Size = app_area_size(values)?;
    let position = if values.next_is("at") {
        values.exactly("at")?;
        let x = values.number("an x on the screen")?;
        let y = values.number("a y on the screen")?;
        Some(ScreenPosition { x, y })
    } else {
        None
    };
    let maximised = values.next_is("maximised");
    if maximised {
        values.exactly("maximised")?;
    }
    Ok(WindowPlace {
        size,
        position,
        maximised,
    })
}

/// A window's place written as a script writes it.
pub fn window_place_words(place: Option<WindowPlace>) -> String {
    let Some(place) = place else {
        return "none".to_owned();
    };
    let mut words = format!("{} by {}", place.size.width, place.size.height);
    if let Some(position) = place.position {
        words.push_str(&format!(" at {} {}", position.x, position.y));
    }
    if place.maximised {
        words.push_str(" maximised");
    }
    words
}
