use drawing::{Colour, DisplayItem, DisplayList, FrameRenderer};
use drawing_vello::{Image, ImageSize, ProcessorRenderer};
use geometry::{Point, Rect, Scale, Size};

const RED: Colour = Colour::opaque(200, 0, 0);

fn pixel(image: &Image, x: usize, y: usize) -> [u8; 4] {
    let start = (y * usize::from(image.width()) + x) * 4;
    image.premultiplied_rgba()[start..start + 4]
        .try_into()
        .unwrap()
}

fn square_at(x: f32) -> DisplayList {
    let mut display_list = DisplayList::new();
    display_list.push(DisplayItem::FillRect {
        rect: Rect::new(Point::new(x, 0.0), Size::new(10.0, 10.0)),
        colour: RED,
    });
    display_list
}

#[test]
fn a_frame_drawn_onto_an_image_fills_it_at_the_scale() {
    let mut image = Image::blank(ImageSize {
        width: 40,
        height: 20,
    });
    ProcessorRenderer::new(0)
        .draw_frame(&square_at(0.0), Scale(2.0), &mut image)
        .unwrap();
    assert_eq!(pixel(&image, 19, 19), [200, 0, 0, 255]);
    assert_eq!(pixel(&image, 20, 0), [0, 0, 0, 0]);
}

#[test]
fn a_frame_drawn_onto_an_image_replaces_the_last_one() {
    let mut image = Image::blank(ImageSize {
        width: 40,
        height: 20,
    });
    let mut renderer = ProcessorRenderer::new(0);
    renderer
        .draw_frame(&square_at(0.0), Scale(1.0), &mut image)
        .unwrap();
    renderer
        .draw_frame(&square_at(20.0), Scale(1.0), &mut image)
        .unwrap();
    assert_eq!(pixel(&image, 5, 5), [0, 0, 0, 0]);
    assert_eq!(pixel(&image, 25, 5), [200, 0, 0, 255]);
}
