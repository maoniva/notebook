use drawing::{Colour, DisplayItem, DisplayList};
use geometry::{Point, Rect, Scale, Size, pixels_from_whole, whole_pixels_nearest};

const PLUS_WEIGHT_TO_LENGTH: f32 = 0.175;

/// Where a control is drawn: its rectangle, and how many device pixels make one of its pixels on the screen.
#[derive(Clone, Copy, Debug)]
pub struct ControlPlace {
    pub rect: Rect,
    pub device_scale: Scale,
}

/// Adds a plus to a display list in `colour`: two bars `length` long crossing at the middle of the control's
/// rectangle, each drawn with its edges on the device pixels.
///
/// Each bar is the whole number of device pixels thick nearest its weight, at least one, and the whole number long
/// nearest `length`, made one longer where needed so that its length and thickness are both even or both odd. The
/// two bars then share their middle, which is the device pixel edge nearest the middle of `rect` when the thickness
/// is even and the middle of a device pixel half a device pixel past it, to the right and below, when it is odd.
pub fn draw_plus(place: ControlPlace, length: u16, colour: Colour, display_list: &mut DisplayList) {
    let ControlPlace {
        rect,
        device_scale: Scale(scale),
    } = place;
    let device = |pixels: f32| whole_pixels_nearest(f64::from(pixels * scale));
    let length = f32::from(length);
    let weight = device(length * PLUS_WEIGHT_TO_LENGTH).max(1);
    let nearest_length = device(length);
    let long = nearest_length + (nearest_length - weight).rem_euclid(2);
    let middle_x = rect.size.width.mul_add(0.5, rect.origin.x);
    let middle_y = rect.size.height.mul_add(0.5, rect.origin.y);
    let start = |middle: f32, span: i32| device(middle - pixels_from_whole(span) / scale / 2.0);
    let (long_left, weight_left) = (start(middle_x, long), start(middle_x, weight));
    let (long_top, weight_top) = (start(middle_y, long), start(middle_y, weight));
    let mut bar = |left: i32, top: i32, width: i32, height: i32| {
        let in_pixels = |device: i32| pixels_from_whole(device) / scale;
        display_list.push(DisplayItem::FillRect {
            rect: Rect::new(
                Point::new(in_pixels(left), in_pixels(top)),
                Size::new(in_pixels(width), in_pixels(height)),
            ),
            colour,
        });
    };
    let arm = (long - weight) / 2;
    bar(long_left, weight_top, long, weight);
    bar(weight_left, long_top, weight, arm);
    bar(weight_left, weight_top + weight, weight, arm);
}
