use geometry::{Point, Rect, Size};
use host_contract::{MenuAnchor, PlatformMenuEntry};

const SIDE_OF_A_BUTTON_AT_A_POINT: f32 = 2.0;

/// Where the empty button lies that a menu opens from, in the app area: over the menu's control, or around its point.
#[must_use]
pub const fn menu_button_rect(anchor: MenuAnchor) -> Rect {
    match anchor {
        MenuAnchor::Control { rect, .. } => rect,
        MenuAnchor::Point(point) => {
            let half = SIDE_OF_A_BUTTON_AT_A_POINT / 2.0;
            Rect::new(
                Point::new(point.x - half, point.y - half),
                Size::new(SIDE_OF_A_BUTTON_AT_A_POINT, SIDE_OF_A_BUTTON_AT_A_POINT),
            )
        }
    }
}

/// The entries of a menu in the groups its separators part.
///
/// `UIKit` shows each group as an inline menu of its own, with a line between two of them. A separator with no entry on one side of it parts nothing.
#[must_use]
pub fn entries_between_lines(entries: &[PlatformMenuEntry]) -> Vec<&[PlatformMenuEntry]> {
    entries
        .split(|entry| *entry == PlatformMenuEntry::Separator)
        .filter(|group| !group.is_empty())
        .collect()
}
