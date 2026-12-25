use geometry::{Scale, Size};
use host_contract::{ScreenPosition, WindowPlace};

use crate::script::steps::{Expectation, InputStep, ReadStep, Step, WindowExpectation};
use crate::script::words::Values;

/// The steps about the window's place, read beside the others.
pub const WINDOW_STEPS: &[(&str, ReadStep)] = &[
    ("window placed", |values| {
        Ok(Step::Input(InputStep::PlaceWindow(window_place(values)?)))
    }),
    ("screen scale changes to", |values| {
        Ok(Step::Input(InputStep::ScreenScale(read_scale(values)?)))
    }),
    ("expect window opens", read_expect_window_opens),
    ("expect saved window place", |values| {
        Ok(Step::Expect(Expectation::Window(
            WindowExpectation::SavedWindowPlace(Some(window_place(values)?)),
        )))
    }),
    ("expect no saved window place", |_| {
        Ok(Step::Expect(Expectation::Window(
            WindowExpectation::SavedWindowPlace(None),
        )))
    }),
];

/// A size written as `<width> by <height>`.
pub fn app_area_size(values: &mut Values) -> Result<Size, String> {
    let width = values.number("a width in pixels")?;
    values.exactly("by")?;
    let height = values.number("a height in pixels")?;
    Ok(Size::new(width, height))
}

/// A screen's scale, in device pixels to a pixel.
pub fn read_scale(values: &mut Values) -> Result<Scale, String> {
    let scale: f32 = values.number("a scale, in device pixels to a pixel")?;
    if scale.is_nan() || scale <= 0.0 {
        return Err(format!("a scale is above 0, and {scale} is not"));
    }
    Ok(Scale(scale))
}

fn read_expect_window_opens(values: &mut Values) -> Result<Step, String> {
    if values.next_is("where") {
        for word in ["where", "the", "host", "chooses"] {
            values.exactly(word)?;
        }
        return Ok(Step::Expect(Expectation::Window(
            WindowExpectation::WindowOpens(None),
        )));
    }
    Ok(Step::Expect(Expectation::Window(
        WindowExpectation::WindowOpens(Some(window_place(values)?)),
    )))
}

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
    let position = place
        .position
        .map(|position| format!(" at {} {}", position.x, position.y))
        .unwrap_or_default();
    let maximised = if place.maximised { " maximised" } else { "" };
    format!(
        "{} by {}{position}{maximised}",
        place.size.width, place.size.height
    )
}
