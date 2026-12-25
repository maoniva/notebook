use drawing::{Colour, DisplayItem, DisplayList};
use geometry::{Point, Rect, Size};

use crate::theme::MISSPELLED_UNDERLINES;

/// Draws a row of round dots under a part of a line `width` wide whose bottom left corner is `left_bottom`: as many
/// whole dots as fit, from its left.
pub fn draw_misspelled_underline(
    left_bottom: Point,
    width: f32,
    colour: Colour,
    display_list: &mut DisplayList,
) {
    let sizes = MISSPELLED_UNDERLINES;
    let top = left_bottom.y - sizes.raise - sizes.dot;
    let mut left = 0.0;
    while left + sizes.dot <= width {
        display_list.push(DisplayItem::FillRoundedRect {
            rect: Rect::new(
                Point::new(left_bottom.x + left, top),
                Size::new(sizes.dot, sizes.dot),
            ),
            corner_radius: sizes.dot / 2.0,
            colour,
        });
        left += sizes.dot + sizes.gap;
    }
}
