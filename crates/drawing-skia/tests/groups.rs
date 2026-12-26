use drawing::{Colour, DisplayItem, DisplayList, Group, Layer, RoundedRectShadow};
use geometry::{Point, Rect, Scaling, Turn, Vector};

use crate::display_lists::{list, rect};

use crate::drawn::{drawn, drawn_at_scale, pixel};
use crate::every_kind_of_item::{every_kind_of_item, fonts};

const RED: Colour = Colour::opaque(200, 0, 0);
const BLUE: Colour = Colour::opaque(0, 0, 200);
const CLEAR: [u8; 4] = [0, 0, 0, 0];

fn group(group: Group) -> DisplayList {
    list([DisplayItem::Group(group)])
}

#[test]
fn a_faded_group_lays_its_items_over_what_is_behind_as_one_picture() {
    let display_list = group(
        Group::new(list([
            DisplayItem::FillRect {
                rect: rect(0.0, 0.0, 20.0, 10.0),
                colour: RED,
            },
            DisplayItem::FillRect {
                rect: rect(10.0, 0.0, 20.0, 10.0),
                colour: BLUE,
            },
        ]))
        .faded(128),
    );
    let image = drawn(&display_list, 40, 10);
    assert_eq!(pixel(&image, 5, 5), [100, 0, 0, 128]);
    assert_eq!(pixel(&image, 15, 5), [0, 0, 100, 128]);
    assert_eq!(pixel(&image, 25, 5), [0, 0, 100, 128]);
    assert_eq!(pixel(&image, 35, 5), CLEAR);
}

/// A frame that fades one item, and one that fades it beside an unseen item far larger than the frame.
pub struct FadedItem {
    pub name: String,
    pub alone: DisplayList,
    pub beside_the_unseen: DisplayList,
}

/// Each kind of item faded, and fills with edges between device pixels, each unturned and turned.
///
/// A rounded rectangle is only unturned: Skia smooths its turned corners by where its texture lies, so they differ by
/// up to 26 in a channel however far the bounds reach past them.
pub fn faded_items() -> Vec<FadedItem> {
    let fills_between_device_pixels = [
        DisplayItem::FillRect {
            rect: rect(10.3, 10.6, 20.4, 0.4),
            colour: RED,
        },
        DisplayItem::FillRoundedRect {
            rect: rect(12.0, 14.0, 20.0, 12.0),
            corner_radius: 6.0,
            colour: BLUE,
        },
    ];
    let items = every_kind_of_item(&fonts()).into_items();
    items
        .into_iter()
        .chain(fills_between_device_pixels)
        .flat_map(|item| {
            let turns: &[f32] = match item {
                DisplayItem::FillRoundedRect { .. } => &[0.0],
                _ => &[0.0, 7.0, 45.0],
            };
            turns
                .iter()
                .map(|degrees| faded_item(&item, *degrees))
                .collect::<Vec<_>>()
        })
        .collect()
}

fn faded_item(item: &DisplayItem, degrees: f32) -> FadedItem {
    let unseen = DisplayItem::FillRect {
        rect: rect(-2000.0, -2000.0, 4000.0, 4000.0),
        colour: Colour {
            alpha: 0,
            ..Colour::WHITE
        },
    };
    let faded = |items: DisplayList| {
        group(
            Group::new(items)
                .turned(Turn::new(Point::new(24.0, 24.0), degrees))
                .moved(Vector::new(8.0, 8.0))
                .faded(200),
        )
    };
    FadedItem {
        name: format!("{item:?} turned by {degrees}"),
        alone: faded(list([item.clone()])),
        beside_the_unseen: faded(list([item.clone(), unseen])),
    }
}

#[test]
fn a_faded_item_draws_the_same_pixels_beside_an_unseen_item_larger_than_the_frame() {
    let unlike: Vec<String> = faded_items()
        .into_iter()
        .filter(|item| {
            drawn(&item.alone, 64, 64).premultiplied_rgba()
                != drawn(&item.beside_the_unseen, 64, 64).premultiplied_rgba()
        })
        .map(|item| item.name)
        .collect();
    assert_eq!(unlike, [""; 0]);
}

#[test]
fn a_clip_inside_a_faded_group_fades_only_what_it_lets_through() {
    let display_list = group(
        Group::new(list([DisplayItem::Clip {
            rect: rect(10.0, 10.0, 40.0, 20.0),
            corner_radius: 10.0,
            items: list([DisplayItem::FillRect {
                rect: rect(0.0, 0.0, 60.0, 40.0),
                colour: BLUE,
            }]),
        }]))
        .faded(128),
    );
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
    let display_list = group(
        Group::new(list([DisplayItem::FillRect {
            rect: rect(20.0, 20.0, 80.0, 50.0),
            colour: BLUE,
        }]))
        .scaled(Scaling::new(Point::new(60.0, 70.0), 0.5)),
    );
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
    let scaled = group(
        Group::new(bar(rect(20.0, 20.0, 80.0, 50.0), 4.0, 6.0))
            .scaled(Scaling::new(Point::new(60.0, 70.0), 0.5)),
    );
    let image = drawn(&scaled, 120, 100);
    assert_eq!(pixel(&image, 60, 57), [0, 0, 200, 255]);
    let below: Vec<u8> = [72, 74, 76]
        .into_iter()
        .map(|y| pixel(&image, 60, y)[3])
        .collect();
    assert_eq!(below, [52, 27, 9]);
}

#[test]
fn a_moved_group_draws_its_items_from_its_own_origin_at_its_offset() {
    let display_list = group(
        Group::new(list([DisplayItem::FillRect {
            rect: rect(0.0, 0.0, 10.0, 10.0),
            colour: BLUE,
        }]))
        .moved(Vector::new(20.0, 5.0)),
    );
    let image = drawn(&display_list, 40, 20);
    assert_eq!(pixel(&image, 20, 5), [0, 0, 200, 255]);
    assert_eq!(pixel(&image, 29, 14), [0, 0, 200, 255]);
    assert_eq!(pixel(&image, 19, 5), CLEAR);
    assert_eq!(pixel(&image, 20, 4), CLEAR);
    assert_eq!(pixel(&image, 30, 14), CLEAR);
    assert_eq!(pixel(&image, 29, 15), CLEAR);
}

#[test]
fn a_turned_group_turns_its_items_clockwise_about_the_point_before_it_is_moved() {
    let display_list = group(
        Group::new(list([DisplayItem::FillRect {
            rect: rect(0.0, 0.0, 20.0, 4.0),
            colour: BLUE,
        }]))
        .turned(Turn::new(Point::new(0.0, 0.0), 90.0))
        .moved(Vector::new(10.0, 2.0)),
    );
    let image = drawn(&display_list, 30, 30);
    assert_eq!(pixel(&image, 7, 3), [0, 0, 200, 255]);
    assert_eq!(pixel(&image, 7, 21), [0, 0, 200, 255]);
    assert_eq!(pixel(&image, 7, 22), CLEAR);
    assert_eq!(pixel(&image, 10, 3), CLEAR);
    assert_eq!(pixel(&image, 5, 3), CLEAR);
    assert_eq!(pixel(&image, 15, 3), CLEAR);
}

#[test]
fn groups_nested_under_a_clip_move_scale_and_fade_together_inside_it() {
    let inner = Group::new(list([DisplayItem::FillRect {
        rect: rect(0.0, 0.0, 40.0, 40.0),
        colour: BLUE,
    }]))
    .moved(Vector::new(10.0, 10.0))
    .faded(128);
    let outer = Group::new(list([DisplayItem::Group(inner)]))
        .scaled(Scaling::new(Point::new(0.0, 0.0), 0.5))
        .moved(Vector::new(20.0, 0.0));
    let display_list = list([DisplayItem::Clip {
        rect: rect(0.0, 0.0, 40.0, 40.0),
        corner_radius: 0.0,
        items: group(outer),
    }]);
    let image = drawn(&display_list, 60, 40);
    assert_eq!(pixel(&image, 25, 5), [0, 0, 100, 128]);
    assert_eq!(pixel(&image, 39, 24), [0, 0, 100, 128]);
    assert_eq!(pixel(&image, 24, 5), CLEAR);
    assert_eq!(pixel(&image, 25, 4), CLEAR);
    assert_eq!(pixel(&image, 25, 25), CLEAR);
    assert_eq!(pixel(&image, 40, 5), CLEAR);
}

#[test]
fn a_layer_group_draws_the_pixels_of_the_plain_group_with_the_same_items() {
    let plain = Group::new(bar(rect(10.0, 10.0, 60.0, 24.0), 3.0, 4.0))
        .scaled(Scaling::new(Point::new(40.0, 22.0), 0.8))
        .moved(Vector::new(5.5, 3.0))
        .faded(200);
    let layer = plain.clone().layered(Layer {
        key: 7,
        content_number: 3,
        covered: rect(0.0, 0.0, 80.0, 50.0),
    });
    assert_eq!(
        drawn(&group(layer), 90, 60).premultiplied_rgba(),
        drawn(&group(plain), 90, 60).premultiplied_rgba()
    );
}
