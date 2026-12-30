use drawing::{Colour, DisplayItem, DisplayList, Path, PathStep};
use geometry::{Point, Rect, Size};

use crate::drawn::{drawn, pixel};

const RED: Colour = Colour::opaque(200, 0, 0);
const BLUE: Colour = Colour::opaque(0, 0, 200);
const CLEAR: [u8; 4] = [0, 0, 0, 0];

#[test]
fn a_rounded_rectangle_leaves_its_corners_clear_and_fills_its_middle() {
    let mut display_list = DisplayList::new();
    display_list.push(DisplayItem::FillRoundedRect {
        rect: Rect::new(Point::new(10.0, 10.0), Size::new(40.0, 20.0)),
        corner_radius: 10.0,
        colour: RED,
    });
    let image = drawn(&display_list, 60, 40);
    assert_eq!(pixel(&image, 10, 10), CLEAR);
    assert_eq!(pixel(&image, 49, 29), CLEAR);
    assert_eq!(pixel(&image, 30, 20), [200, 0, 0, 255]);
    assert_eq!(pixel(&image, 30, 10), [200, 0, 0, 255]);
    assert_eq!(pixel(&image, 20, 29), [200, 0, 0, 255]);
}

#[test]
fn a_stroked_rounded_rectangle_inks_along_its_edge_and_leaves_its_corners_and_middle_clear() {
    let mut display_list = DisplayList::new();
    display_list.push(DisplayItem::StrokeRoundedRect {
        rect: Rect::new(Point::new(10.0, 10.0), Size::new(40.0, 20.0)),
        corner_radius: 10.0,
        width: 4.0,
        colour: BLUE,
    });
    let image = drawn(&display_list, 60, 40);
    assert_eq!(pixel(&image, 30, 8), [0, 0, 200, 255]);
    assert_eq!(pixel(&image, 30, 11), [0, 0, 200, 255]);
    assert_eq!(pixel(&image, 30, 28), [0, 0, 200, 255]);
    assert_eq!(pixel(&image, 50, 20), [0, 0, 200, 255]);
    assert_eq!(pixel(&image, 30, 7), CLEAR);
    assert_eq!(pixel(&image, 30, 20), CLEAR);
    assert_eq!(pixel(&image, 10, 10), CLEAR);
    assert_eq!(pixel(&image, 49, 29), CLEAR);
}

#[test]
fn a_stroked_path_inks_along_its_line_with_round_ends_and_leaves_the_rest_clear() {
    let mut display_list = DisplayList::new();
    display_list.push(DisplayItem::StrokePath {
        path: Path::new(vec![
            PathStep::MoveTo(Point::new(10.0, 20.0)),
            PathStep::LineTo(Point::new(40.0, 20.0)),
            PathStep::CubicTo(
                Point::new(45.0, 20.0),
                Point::new(50.0, 25.0),
                Point::new(50.0, 30.0),
            ),
        ]),
        width: 4.0,
        colour: BLUE,
    });
    let image = drawn(&display_list, 60, 40);
    assert_eq!(pixel(&image, 25, 19), [0, 0, 200, 255]);
    assert_eq!(pixel(&image, 25, 20), [0, 0, 200, 255]);
    assert_eq!(pixel(&image, 9, 19), [0, 0, 200, 255]);
    assert_eq!(pixel(&image, 49, 29), [0, 0, 200, 255]);
    assert_eq!(pixel(&image, 50, 30), [0, 0, 200, 255]);
    assert_eq!(pixel(&image, 25, 24), CLEAR);
    assert_eq!(pixel(&image, 5, 20), CLEAR);
    assert_eq!(pixel(&image, 50, 34), CLEAR);
}

#[test]
fn a_filled_path_inks_all_it_encloses_closing_its_last_side_and_leaves_the_rest_clear() {
    let mut display_list = DisplayList::new();
    display_list.push(DisplayItem::FillPath {
        path: Path::new(vec![
            PathStep::MoveTo(Point::new(10.0, 10.0)),
            PathStep::LineTo(Point::new(40.0, 10.0)),
            PathStep::CubicTo(
                Point::new(50.0, 10.0),
                Point::new(50.0, 30.0),
                Point::new(40.0, 30.0),
            ),
            PathStep::LineTo(Point::new(10.0, 30.0)),
        ]),
        colour: BLUE,
    });
    let image = drawn(&display_list, 60, 40);
    assert_eq!(pixel(&image, 10, 20), [0, 0, 200, 255]);
    assert_eq!(pixel(&image, 25, 20), [0, 0, 200, 255]);
    assert_eq!(pixel(&image, 46, 20), [0, 0, 200, 255]);
    assert_eq!(pixel(&image, 9, 20), CLEAR);
    assert_eq!(pixel(&image, 48, 20), CLEAR);
    assert_eq!(pixel(&image, 46, 10), CLEAR);
    assert_eq!(pixel(&image, 25, 30), CLEAR);
}

#[test]
fn a_clip_draws_its_items_only_inside_its_rounded_rectangle() {
    let mut clipped = DisplayList::new();
    clipped.push(DisplayItem::FillRect {
        rect: Rect::new(Point::new(0.0, 0.0), Size::new(60.0, 40.0)),
        colour: BLUE,
    });
    let mut display_list = DisplayList::new();
    display_list.push(DisplayItem::Clip {
        rect: Rect::new(Point::new(10.0, 10.0), Size::new(40.0, 20.0)),
        corner_radius: 10.0,
        items: clipped,
    });
    display_list.push(DisplayItem::FillRect {
        rect: Rect::new(Point::new(0.0, 0.0), Size::new(4.0, 4.0)),
        colour: BLUE,
    });
    let image = drawn(&display_list, 60, 40);
    assert_eq!(pixel(&image, 30, 20), [0, 0, 200, 255]);
    assert_eq!(pixel(&image, 5, 20), CLEAR);
    assert_eq!(pixel(&image, 10, 10), CLEAR);
    assert_eq!(pixel(&image, 55, 35), CLEAR);
    assert_eq!(pixel(&image, 2, 2), [0, 0, 200, 255]);
}
