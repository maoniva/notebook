use drawing::{Colour, DisplayItem, DisplayList, RoundedRectShadow};
use geometry::{Point, Rect, Scaling, Size};

use crate::drawn::{drawn, drawn_at_scale, pixel};

const RED: Colour = Colour::opaque(200, 0, 0);
const BLUE: Colour = Colour::opaque(0, 0, 200);
const CLEAR: [u8; 4] = [0, 0, 0, 0];

const fn rect(x: f32, y: f32, width: f32, height: f32) -> Rect {
    Rect::new(Point::new(x, y), Size::new(width, height))
}

fn list(items: impl IntoIterator<Item = DisplayItem>) -> DisplayList {
    let mut display_list = DisplayList::new();
    for item in items {
        display_list.push(item);
    }
    display_list
}

#[test]
fn a_faded_group_lays_its_items_over_what_is_behind_as_one_picture() {
    let display_list = list([DisplayItem::Faded {
        opacity: 128,
        items: list([
            DisplayItem::FillRect {
                rect: rect(0.0, 0.0, 20.0, 10.0),
                colour: RED,
            },
            DisplayItem::FillRect {
                rect: rect(10.0, 0.0, 20.0, 10.0),
                colour: BLUE,
            },
        ]),
    }]);
    let image = drawn(&display_list, 40, 10);
    assert_eq!(pixel(&image, 5, 5), [100, 0, 0, 128]);
    assert_eq!(pixel(&image, 15, 5), [0, 0, 100, 128]);
    assert_eq!(pixel(&image, 25, 5), [0, 0, 100, 128]);
    assert_eq!(pixel(&image, 35, 5), CLEAR);
}

#[test]
fn a_clip_inside_a_faded_group_fades_only_what_it_lets_through() {
    let display_list = list([DisplayItem::Faded {
        opacity: 128,
        items: list([DisplayItem::Clip {
            rect: rect(10.0, 10.0, 40.0, 20.0),
            corner_radius: 10.0,
            items: list([DisplayItem::FillRect {
                rect: rect(0.0, 0.0, 60.0, 40.0),
                colour: BLUE,
            }]),
        }]),
    }]);
    let image = drawn(&display_list, 60, 40);
    assert_eq!(pixel(&image, 30, 20), [0, 0, 100, 128]);
    assert_eq!(pixel(&image, 10, 10), CLEAR);
    assert_eq!(pixel(&image, 5, 20), CLEAR);
}

#[test]
fn a_clip_with_square_corners_lets_through_whole_device_pixels_where_its_edges_fall_between_them() {
    let display_list = list([DisplayItem::Clip {
        rect: rect(5.15, 2.0, 10.2, 3.0),
        corner_radius: 0.0,
        items: list([DisplayItem::FillRect {
            rect: rect(0.0, 0.0, 20.0, 10.0),
            colour: RED,
        }]),
    }]);
    let image = drawn_at_scale(&display_list, 40, 20, 2.0);
    assert_eq!(pixel(&image, 9, 6), CLEAR);
    assert_eq!(pixel(&image, 10, 6), [200, 0, 0, 255]);
    assert_eq!(pixel(&image, 30, 6), [200, 0, 0, 255]);
    assert_eq!(pixel(&image, 31, 6), CLEAR);
}

#[test]
fn a_clip_with_square_corners_narrower_than_half_a_device_pixel_lets_nothing_through() {
    let display_list = list([DisplayItem::Clip {
        rect: rect(5.0, 2.0, 0.2, 3.0),
        corner_radius: 0.0,
        items: list([DisplayItem::FillRect {
            rect: rect(0.0, 0.0, 20.0, 10.0),
            colour: RED,
        }]),
    }]);
    let image = drawn_at_scale(&display_list, 40, 20, 2.0);
    assert_eq!(pixel(&image, 10, 6), CLEAR);
}

#[test]
fn a_scaled_group_draws_its_items_at_the_scaled_size_about_the_point() {
    let display_list = list([DisplayItem::Scaled {
        scaling: Scaling::new(Point::new(60.0, 70.0), 0.5),
        items: list([DisplayItem::FillRect {
            rect: rect(20.0, 20.0, 80.0, 50.0),
            colour: BLUE,
        }]),
    }]);
    let image = drawn(&display_list, 120, 100);
    assert_eq!(pixel(&image, 40, 45), [0, 0, 200, 255]);
    assert_eq!(pixel(&image, 79, 69), [0, 0, 200, 255]);
    assert_eq!(pixel(&image, 39, 45), CLEAR);
    assert_eq!(pixel(&image, 40, 44), CLEAR);
    assert_eq!(pixel(&image, 80, 69), CLEAR);
    assert_eq!(pixel(&image, 79, 70), CLEAR);
}

fn bar(rect: Rect, shadow_drop: f32, shadow_blur_deviation: f32) -> DisplayList {
    list([
        DisplayItem::RoundedRectShadow(RoundedRectShadow {
            rect,
            corner_radius: rect.size.height / 2.0,
            drop: shadow_drop,
            blur_deviation: shadow_blur_deviation,
            colour: Colour {
                red: 0,
                green: 0,
                blue: 0,
                alpha: 120,
            },
        }),
        DisplayItem::FillRoundedRect {
            rect,
            corner_radius: rect.size.height / 2.0,
            colour: BLUE,
        },
    ])
}

#[test]
fn a_scaled_group_draws_its_shadows_blur_as_at_the_scaled_size() {
    let scaled = list([DisplayItem::Scaled {
        scaling: Scaling::new(Point::new(60.0, 70.0), 0.5),
        items: bar(rect(20.0, 20.0, 80.0, 50.0), 4.0, 6.0),
    }]);
    let image = drawn(&scaled, 120, 100);
    assert_eq!(pixel(&image, 60, 57), [0, 0, 200, 255]);
    let below: Vec<u8> = [72, 74, 76]
        .into_iter()
        .map(|y| pixel(&image, 60, y)[3])
        .collect();
    assert_eq!(below, [53, 27, 10]);
}
