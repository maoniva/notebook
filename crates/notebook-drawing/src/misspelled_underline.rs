use drawing::{Colour, DisplayItem, DisplayList};
use geometry::{Point, Rect, Size, pixels_from_whole};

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
    let whole_dots = (0..)
        .map(|dot| pixels_from_whole(dot) * (sizes.dot + sizes.gap))
        .take_while(|left| left + sizes.dot <= width);
    for left in whole_dots {
        display_list.push(DisplayItem::FillRoundedRect {
            rect: Rect::new(
                Point::new(left_bottom.x + left, top),
                Size::new(sizes.dot, sizes.dot),
            ),
            corner_radius: sizes.dot / 2.0,
            colour,
        });
    }
}
