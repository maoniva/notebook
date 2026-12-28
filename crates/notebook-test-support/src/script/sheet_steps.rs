use drawing::{DisplayItem, DisplayList};
use geometry::{Point, Rect, Size, Vector};
use host_contract::{App, Frame, SheetArea};
use host_test::{KeyboardOverSheet, TestHost};

use crate::script::steps::{ReadStep, Step};
use crate::script::words::Values;

/// A step about a platform sheet: the person dismissing it, a keyboard over it coming or going, or an expectation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SheetStep {
    PersonDismisses,
    Keyboard(Option<KeyboardOverSheet>),
    ExpectShown(Size),
    ExpectNotShown,
    ExpectDrawn(bool),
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
        Ok(Step::Sheet(SheetStep::ExpectShown(Size::new(
            width, height,
        ))))
    }),
    ("expect no sheet", |_| {
        Ok(Step::Sheet(SheetStep::ExpectNotShown))
    }),
    ("expect sheet drawn", |_| {
        Ok(Step::Sheet(SheetStep::ExpectDrawn(true)))
    }),
    ("expect no sheet drawn", |_| {
        Ok(Step::Sheet(SheetStep::ExpectDrawn(false)))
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

/// Takes `step` on `host`.
///
/// # Errors
///
/// Returns how the sheet differs from what an expectation says.
pub fn take_sheet_step<A: App>(host: &mut TestHost<A>, step: SheetStep) -> Result<(), String> {
    let shown = host.state().sheet.map(|sheet| sheet.size);
    match step {
        SheetStep::PersonDismisses => {
            host.dismiss_sheet();
            Ok(())
        }
        SheetStep::Keyboard(_) if shown.is_none() => {
            Err("expected a sheet for the keyboard to cover, but the host shows none".to_owned())
        }
        SheetStep::Keyboard(keyboard) => {
            host.set_keyboard_over_sheet(keyboard);
            Ok(())
        }
        SheetStep::ExpectShown(expected) if shown == Some(expected) => Ok(()),
        SheetStep::ExpectShown(expected) => Err(format!(
            "expected {}, but the host shows {}",
            said(Some(expected)),
            said(shown)
        )),
        SheetStep::ExpectNotShown if shown.is_none() => Ok(()),
        SheetStep::ExpectNotShown => Err(format!(
            "expected no sheet, but the host shows {}",
            said(shown)
        )),
        SheetStep::ExpectDrawn(expected) => check_drawn(host.last_frame(), expected),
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

fn draws_something(display_list: &DisplayList) -> bool {
    display_list.items().iter().any(|item| match item {
        DisplayItem::Group(group) => draws_something(&group.items),
        DisplayItem::Clip { items, .. } => draws_something(items),
        _ => true,
    })
}
