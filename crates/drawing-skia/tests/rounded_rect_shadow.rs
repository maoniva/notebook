use drawing::{Colour, DisplayItem, DisplayList, RoundedRectShadow};
use drawing_skia::Image;
use geometry::{Point, Rect, Size};

use crate::drawn::drawn;

const SHADOW: Colour = Colour {
    red: 0,
    green: 0,
    blue: 0,
    alpha: 200,
};

fn shadow_alpha(image: &Image, x: usize, y: usize) -> u8 {
    image.premultiplied_rgba()[(y * usize::from(image.width()) + x) * 4 + 3]
}

fn shadow_of_a_bar() -> Image {
    let mut display_list = DisplayList::new();
    display_list.push(DisplayItem::RoundedRectShadow(RoundedRectShadow {
        rect: Rect::new(Point::new(40.0, 40.0), Size::new(120.0, 36.0)),
        corner_radius: 18.0,
        drop: 4.0,
        blur_deviation: 6.0,
        colour: SHADOW,
    }));
    drawn(&display_list, 200, 120)
}

#[test]
fn a_shadow_leaves_its_rectangle_clear_so_a_see_through_fill_shows_no_shadow() {
    let image = shadow_of_a_bar();
    assert_eq!(shadow_alpha(&image, 100, 58), 0);
    assert_eq!(shadow_alpha(&image, 100, 75), 0);
    assert_eq!(shadow_alpha(&image, 41, 58), 0);
}

const GAUSSIAN_OF_DEVIATION_6_BELOW_THE_EDGE: [u8; 6] = [144, 93, 45, 16, 4, 0];
const SKIAS_BOX_BLUR_FROM_GAUSSIAN: u8 = 3;

#[test]
fn a_shadow_fades_below_its_rectangle_within_skias_box_blur_of_a_gaussian_to_clear() {
    let image = shadow_of_a_bar();
    let below: Vec<u8> = [76, 80, 84, 88, 92, 99]
        .into_iter()
        .map(|y| shadow_alpha(&image, 100, y))
        .collect();
    assert_eq!(below, [146, 93, 43, 13, 2, 0]);
    for (drawn, gaussian) in below.iter().zip(GAUSSIAN_OF_DEVIATION_6_BELOW_THE_EDGE) {
        assert!(drawn.abs_diff(gaussian) <= SKIAS_BOX_BLUR_FROM_GAUSSIAN);
    }
}

#[test]
fn a_dropped_shadow_is_deeper_below_its_rectangle_than_above_it() {
    let image = shadow_of_a_bar();
    assert_eq!(shadow_alpha(&image, 100, 39), 43);
    assert_eq!(shadow_alpha(&image, 100, 76), 146);
}

#[test]
fn a_shadow_dropped_upward_fades_out_above_its_rectangle_with_nothing_cut_off() {
    let mut display_list = DisplayList::new();
    display_list.push(DisplayItem::RoundedRectShadow(RoundedRectShadow {
        rect: Rect::new(Point::new(40.0, 40.0), Size::new(120.0, 36.0)),
        corner_radius: 18.0,
        drop: -10.0,
        blur_deviation: 2.0,
        colour: SHADOW,
    }));
    let image = drawn(&display_list, 200, 120);
    let above: Vec<u8> = [22, 24, 26, 28, 30, 32, 36, 39]
        .into_iter()
        .map(|y| shadow_alpha(&image, 100, y))
        .collect();
    assert_eq!(above, [0, 0, 10, 50, 117, 175, 200, 200]);
    assert_eq!(shadow_alpha(&image, 100, 77), 0);
}
