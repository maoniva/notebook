use drawing::{Colour, DisplayItem, DisplayList};
use geometry::{Point, Rect, Size};

use crate::drawn::{drawn, pixel};

fn black_behind(fading: DisplayItem) -> DisplayList {
    let mut display_list = DisplayList::new();
    display_list.push(DisplayItem::FillRect {
        rect: Rect::new(Point::new(0.0, 0.0), Size::new(10.0, 120.0)),
        colour: Colour::BLACK,
    });
    display_list.push(fading);
    display_list
}

const FADING_RECT: Rect = Rect::new(Point::new(0.0, 10.0), Size::new(10.0, 100.0));

#[test]
fn a_rectangle_fading_down_covers_black_with_white_at_its_top_and_none_at_its_bottom() {
    let image = drawn(
        &black_behind(DisplayItem::FillRectFadingDown {
            rect: FADING_RECT,
            colour: Colour::WHITE,
        }),
        10,
        120,
    );
    assert_eq!(pixel(&image, 5, 5), [0, 0, 0, 255]);
    assert_eq!(pixel(&image, 5, 10), [254, 254, 254, 255]);
    assert_eq!(pixel(&image, 5, 60), [126, 126, 126, 255]);
    assert_eq!(pixel(&image, 5, 109), [1, 1, 1, 255]);
    assert_eq!(pixel(&image, 5, 115), [0, 0, 0, 255]);
}

#[test]
fn a_rectangle_fading_up_covers_black_with_none_at_its_top_and_white_at_its_bottom() {
    let image = drawn(
        &black_behind(DisplayItem::FillRectFadingUp {
            rect: FADING_RECT,
            colour: Colour::WHITE,
        }),
        10,
        120,
    );
    assert_eq!(pixel(&image, 5, 5), [0, 0, 0, 255]);
    assert_eq!(pixel(&image, 5, 10), [1, 1, 1, 255]);
    assert_eq!(pixel(&image, 5, 60), [129, 129, 129, 255]);
    assert_eq!(pixel(&image, 5, 109), [254, 254, 254, 255]);
    assert_eq!(pixel(&image, 5, 115), [0, 0, 0, 255]);
}
