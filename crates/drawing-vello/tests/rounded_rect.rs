use drawing::{Colour, DisplayItem, DisplayList};
use drawing_vello::ProcessorRenderer;
use geometry::{Point, Rect, Size};

const RED: Colour = Colour::opaque(200, 0, 0);

fn pixel(image: &drawing_vello::Image, x: usize, y: usize) -> [u8; 4] {
    let start = (y * usize::from(image.width()) + x) * 4;
    image.premultiplied_rgba()[start..start + 4]
        .try_into()
        .unwrap()
}

#[test]
fn a_rounded_rectangle_leaves_its_corners_clear_and_fills_its_middle() {
    let mut display_list = DisplayList::new();
    display_list.push(DisplayItem::FillRoundedRect {
        rect: Rect::new(Point::new(10.0, 10.0), Size::new(40.0, 20.0)),
        corner_radius: 10.0,
        colour: RED,
    });
    let image = ProcessorRenderer::new(0).draw(&display_list, 60, 40);
    assert_eq!(pixel(&image, 10, 10), [0, 0, 0, 0]);
    assert_eq!(pixel(&image, 49, 29), [0, 0, 0, 0]);
    assert_eq!(pixel(&image, 30, 20), [200, 0, 0, 255]);
    assert_eq!(pixel(&image, 30, 10), [200, 0, 0, 255]);
    assert_eq!(pixel(&image, 20, 29), [200, 0, 0, 255]);
}
