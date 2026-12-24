use geometry::{Point, Rect, Size};
use host_contract::AppArea;

/// The part of the app area that neither the platform nor an on-screen keyboard covers.
pub fn uncovered_room(area: &AppArea) -> Rect {
    let covered = area.covered;
    let bottom = area
        .keyboard
        .map_or(area.size.height - covered.bottom, |keyboard| {
            keyboard.origin.y.min(area.size.height - covered.bottom)
        });
    Rect::new(
        Point::new(covered.left, covered.top),
        Size::new(
            (area.size.width - covered.left - covered.right).max(0.0),
            (bottom - covered.top).max(0.0),
        ),
    )
}
