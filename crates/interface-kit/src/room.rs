use geometry::{Insets, Point, Rect, Size};
use host_contract::AppArea;

/// How far in from each edge of the app area the platform or an on-screen keyboard covers it.
pub fn covered_insets_with_keyboard(area: &AppArea) -> Insets {
    let under_keyboard = area.keyboard.map_or(0.0, |keyboard| {
        (area.size.height - keyboard.origin.y).max(0.0)
    });
    Insets {
        bottom: area.covered.bottom.max(under_keyboard),
        ..area.covered
    }
}

/// The part of the app area that neither the platform nor an on-screen keyboard covers.
#[must_use]
pub fn uncovered_room(area: &AppArea) -> Rect {
    let covered = covered_insets_with_keyboard(area);
    Rect::new(
        Point::new(covered.left, covered.top),
        Size::new(
            (area.size.width - covered.left - covered.right).max(0.0),
            (area.size.height - covered.top - covered.bottom).max(0.0),
        ),
    )
}
