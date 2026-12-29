use drawing::{Colour, DisplayItem, DisplayList};
use geometry::{Point, Rect, Size, Vector};
use host_contract::{App, Frame, HostState, SheetArea};
use host_test::{KeyboardOverSheet, TestHost};

use crate::script::steps::{ReadStep, Step};
use crate::script::words::Values;

/// A step about a platform sheet: the person dismissing it, a keyboard over it coming or going, or an expectation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SheetStep {
    PersonDismisses,
    Keyboard(Option<KeyboardOverSheet>),
    Expect(ExpectedSheet),
}

/// What an expectation says of the platform sheet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ExpectedSheet {
    Shown(Size),
    NotShown,
    Drawn(bool),
    DrawnWithoutBackground,
}

/// The steps about a platform sheet.
pub const SHEET_STEPS: &[(&str, ReadStep)] = &[
    ("person dismisses sheet", |_| {
        Ok(Step::Sheet(SheetStep::PersonDismisses))
    }),
    ("keyboard covers", read_keyboard_covers),
    ("keyboard uncovers sheet", |_| {
        Ok(Step::Sheet(SheetStep::Keyboard(None)))
    }),
    ("expect sheet", |values| {
        let width = values.number("a width in pixels")?;
        values.exactly("by")?;
        let height = values.number("a height in pixels")?;
        Ok(Step::Sheet(SheetStep::Expect(ExpectedSheet::Shown(
            Size::new(width, height),
        ))))
    }),
    ("expect no sheet", |_| {
        Ok(Step::Sheet(SheetStep::Expect(ExpectedSheet::NotShown)))
    }),
    ("expect sheet drawn", |_| {
        Ok(Step::Sheet(SheetStep::Expect(ExpectedSheet::Drawn(true))))
    }),
    ("expect no sheet drawn", |_| {
        Ok(Step::Sheet(SheetStep::Expect(ExpectedSheet::Drawn(false))))
    }),
    ("expect sheet draws no background", |_| {
        Ok(Step::Sheet(SheetStep::Expect(
            ExpectedSheet::DrawnWithoutBackground,
        )))
    }),
];

fn read_keyboard_covers(values: &mut Values) -> Result<Step, String> {
    let covered_height = values.number("a height in pixels")?;
    for word in ["pixels", "of", "sheet"] {
        values.exactly(word)?;
    }
    let added_sheet_height = if values.next_is("and") {
        for word in ["and", "makes", "it"] {
            values.exactly(word)?;
        }
        let taller_by = values.number("a height in pixels")?;
        values.exactly("pixels")?;
        values.exactly("taller")?;
        taller_by
    } else {
        0.0
    };
    Ok(Step::Sheet(SheetStep::Keyboard(Some(KeyboardOverSheet {
        covered_height,
        added_sheet_height,
    }))))
}

/// Reads `in sheet` where a place ends with it, and gives how far the place lies from the same one in the app area.
pub fn corner_of_named_area(values: &mut Values) -> Result<Vector, String> {
    if !values.next_is("in") {
        return Ok(Vector::new(0.0, 0.0));
    }
    values.exactly("in")?;
    values.exactly("sheet")?;
    Ok(Vector::new(SheetArea::CORNER.x, SheetArea::CORNER.y))
}

/// `point`, read before the words `in sheet` where it ends with them, in app area coordinates.
pub fn point_in_its_area(point: Point, values: &mut Values) -> Result<Point, String> {
    corner_of_named_area(values).map(|corner| point.moved_by(corner))
}

/// `rect`, read before the words `in sheet` where it ends with them, in app area coordinates.
pub fn rect_in_its_area(rect: Rect, values: &mut Values) -> Result<Rect, String> {
    corner_of_named_area(values).map(|corner| rect.moved_by(corner))
}

/// Takes `step` on `host`, which shows a page of controls.
///
/// # Errors
///
/// Returns how the sheet differs from what an expectation says.
pub fn take_sheet_step<A: App>(host: &mut TestHost<A>, step: SheetStep) -> Result<(), String> {
    match step {
        SheetStep::PersonDismisses => {
            check_a_sheet_shows(host.state())?;
            host.dismiss_sheet();
        }
        SheetStep::Keyboard(keyboard) => {
            check_a_sheet_shows(host.state())?;
            host.set_keyboard_over_sheet(keyboard);
        }
        SheetStep::Expect(expected) => {
            return check_sheet(expected, host.state(), host.last_frame());
        }
    }
    Ok(())
}

/// Fails unless a sheet shows for a keyboard to cover or for the person to dismiss.
///
/// # Errors
///
/// Returns that the host shows none.
pub fn check_a_sheet_shows(state: &HostState) -> Result<(), String> {
    if state.sheet.is_some() {
        return Ok(());
    }
    Err("expected a sheet for the person to use, but the host shows none".to_owned())
}

/// Checks the sheet of `state`, and what `last_frame` draws in it, against `expected`.
///
/// # Errors
///
/// Returns how they differ.
pub fn check_sheet(
    expected: ExpectedSheet,
    state: &HostState,
    last_frame: Option<&Frame>,
) -> Result<(), String> {
    let shown = state.sheet.map(|sheet| sheet.size);
    match expected {
        ExpectedSheet::Shown(expected) if shown == Some(expected) => Ok(()),
        ExpectedSheet::Shown(expected) => Err(format!(
            "expected {}, but the host shows {}",
            said(Some(expected)),
            said(shown)
        )),
        ExpectedSheet::NotShown if shown.is_none() => Ok(()),
        ExpectedSheet::NotShown => Err(format!(
            "expected no sheet, but the host shows {}",
            said(shown)
        )),
        ExpectedSheet::Drawn(expected) => check_drawn(last_frame, expected),
        ExpectedSheet::DrawnWithoutBackground => {
            check_drawn(last_frame, true)?;
            check_no_background(last_frame)
        }
    }
}

fn said(sheet: Option<Size>) -> String {
    sheet.map_or_else(
        || "no sheet".to_owned(),
        |size| format!("a sheet {} by {}", size.width, size.height),
    )
}

fn check_drawn(frame: Option<&Frame>, expected: bool) -> Result<(), String> {
    let drawn = frame
        .and_then(|frame| frame.sheet.as_ref())
        .is_some_and(|sheet| draws_something(&sheet.display_list));
    if drawn == expected {
        return Ok(());
    }
    Err(if expected {
        "expected the last frame to draw the sheet, but it draws nothing there".to_owned()
    } else {
        "expected the last frame to draw no sheet, but it draws one".to_owned()
    })
}

fn check_no_background(frame: Option<&Frame>) -> Result<(), String> {
    let sheet = frame.and_then(|frame| frame.sheet.as_ref());
    let background = sheet.and_then(|sheet| {
        let whole = Rect::new(Point::new(0.0, 0.0), sheet.size);
        fill_over(whole, &sheet.display_list)
    });
    background.map_or(Ok(()), |colour| {
        Err(format!(
            "expected the last frame to leave the sheet's background to the platform, but it fills the sheet with {colour:?}"
        ))
    })
}

fn fill_over(whole: Rect, display_list: &DisplayList) -> Option<Colour> {
    display_list.items().iter().find_map(|item| match item {
        DisplayItem::Group(group) => {
            let offset = Vector::new(-group.offset.x, -group.offset.y);
            fill_over(whole.moved_by(offset), &group.items)
        }
        DisplayItem::Clip { items, .. } => fill_over(whole, items),
        DisplayItem::FillRect { rect, colour }
        | DisplayItem::FillRoundedRect { rect, colour, .. } => {
            (rect.overlap(whole) == Some(whole)).then_some(*colour)
        }
        _ => None,
    })
}

fn draws_something(display_list: &DisplayList) -> bool {
    display_list.items().iter().any(|item| match item {
        DisplayItem::Group(group) => draws_something(&group.items),
        DisplayItem::Clip { items, .. } => draws_something(items),
        _ => true,
    })
}
