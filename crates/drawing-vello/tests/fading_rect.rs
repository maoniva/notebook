use drawing::{Colour, DisplayItem, DisplayList};
use drawing_vello::ProcessorRenderer;
use geometry::{Point, Rect, Size};

fn pixel(image: &drawing_vello::Image, x: usize, y: usize) -> [u8; 4] {
    let start = (y * usize::from(image.width()) + x) * 4;
    image.premultiplied_rgba()[start..start + 4]
        .try_into()
        .unwrap()
}

#[test]
fn a_rectangle_fading_down_covers_black_with_white_at_its_top_and_none_at_its_bottom() {
    let mut display_list = DisplayList::new();
    display_list.push(DisplayItem::FillRect {
        rect: Rect::new(Point::new(0.0, 0.0), Size::new(10.0, 120.0)),
        colour: Colour::BLACK,
    });
    display_list.push(DisplayItem::FillRectFadingDown {
        rect: Rect::new(Point::new(0.0, 10.0), Size::new(10.0, 100.0)),
        colour: Colour::WHITE,
    });
    let image = ProcessorRenderer::new().draw(&display_list, 10, 120);

    assert_eq!(pixel(&image, 5, 5), [0, 0, 0, 255]);
    assert_eq!(pixel(&image, 5, 10), [254, 254, 254, 255]);
    assert_eq!(pixel(&image, 5, 60), [127, 127, 127, 255]);
    assert_eq!(pixel(&image, 5, 109), [2, 2, 2, 255]);
    assert_eq!(pixel(&image, 5, 115), [0, 0, 0, 255]);
}

#[test]
fn a_rectangle_fading_up_covers_black_with_none_at_its_top_and_white_at_its_bottom() {
    let mut display_list = DisplayList::new();
    display_list.push(DisplayItem::FillRect {
        rect: Rect::new(Point::new(0.0, 0.0), Size::new(10.0, 120.0)),
        colour: Colour::BLACK,
    });
    display_list.push(DisplayItem::FillRectFadingUp {
        rect: Rect::new(Point::new(0.0, 10.0), Size::new(10.0, 100.0)),
        colour: Colour::WHITE,
    });
    let image = ProcessorRenderer::new().draw(&display_list, 10, 120);

    assert_eq!(pixel(&image, 5, 5), [0, 0, 0, 255]);
    assert_eq!(pixel(&image, 5, 10), [1, 1, 1, 255]);
    assert_eq!(pixel(&image, 5, 60), [128, 128, 128, 255]);
    assert_eq!(pixel(&image, 5, 109), [253, 253, 253, 255]);
    assert_eq!(pixel(&image, 5, 115), [0, 0, 0, 255]);
}
