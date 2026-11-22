use drawing::{Colour, DisplayItem, DisplayList, RoundedRectShadow};
use drawing_vello::ProcessorRenderer;
use geometry::{Point, Rect, Size};

const SHADOW: Colour = Colour {
    red: 0,
    green: 0,
    blue: 0,
    alpha: 200,
};

fn shadow_alpha(image: &drawing_vello::Image, x: usize, y: usize) -> u8 {
    image.premultiplied_rgba()[(y * usize::from(image.width()) + x) * 4 + 3]
}

fn shadow_of_a_bar() -> drawing_vello::Image {
    let mut display_list = DisplayList::new();
    display_list.push(DisplayItem::RoundedRectShadow(RoundedRectShadow {
        rect: Rect::new(Point::new(40.0, 40.0), Size::new(120.0, 36.0)),
        corner_radius: 18.0,
        drop: 4.0,
        blur_deviation: 6.0,
        colour: SHADOW,
    }));
    ProcessorRenderer::new().draw(&display_list, 200, 120)
}

#[test]
fn a_shadow_leaves_its_rectangle_clear_so_a_see_through_fill_shows_no_shadow() {
    let image = shadow_of_a_bar();
    assert_eq!(shadow_alpha(&image, 100, 58), 0);
    assert_eq!(shadow_alpha(&image, 100, 75), 0);
    assert_eq!(shadow_alpha(&image, 41, 58), 0);
}

#[test]
fn a_shadow_fades_below_its_rectangle_as_a_gaussian_does_to_clear() {
    let image = shadow_of_a_bar();
    let below: Vec<u8> = [76, 80, 84, 88, 92, 99]
        .into_iter()
        .map(|y| shadow_alpha(&image, 100, y))
        .collect();
    assert_eq!(below, [144, 93, 45, 16, 4, 0]);
}

#[test]
fn a_dropped_shadow_is_deeper_below_its_rectangle_than_above_it() {
    let image = shadow_of_a_bar();
    assert_eq!(shadow_alpha(&image, 100, 39), 45);
    assert_eq!(shadow_alpha(&image, 100, 76), 144);
}
