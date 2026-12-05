use drawing::{Colour, DisplayItem, DisplayList, FrameRenderer};
use drawing_skia::{Image, ImageSize, ProcessorRenderer};
use geometry::{Point, Rect, Scale, Size};

const RED: Colour = Colour::opaque(200, 0, 0);
const BLUE: Colour = Colour::opaque(0, 0, 200);
const SEE_THROUGH_GREEN: Colour = Colour {
    red: 0,
    green: 200,
    blue: 0,
    alpha: 128,
};

fn pixel(image: &Image, x: usize, y: usize) -> [u8; 4] {
    let start = (y * usize::from(image.width()) + x) * 4;
    image.premultiplied_rgba()[start..start + 4]
        .try_into()
        .unwrap()
}

fn fill(display_list: &mut DisplayList, x: f32, y: f32, colour: Colour) {
    display_list.push(DisplayItem::FillRect {
        rect: Rect::new(Point::new(x, y), Size::new(10.0, 10.0)),
        colour,
    });
}

fn blank_image() -> Image {
    Image::blank(ImageSize {
        width: 40,
        height: 20,
    })
}

#[test]
fn a_frame_fills_its_rectangles_at_the_scale() {
    let mut display_list = DisplayList::new();
    fill(&mut display_list, 0.0, 0.0, RED);
    let mut image = blank_image();
    ProcessorRenderer::new()
        .draw_frame(&display_list, Scale(2.0), &mut image)
        .unwrap();
    assert_eq!(pixel(&image, 0, 0), [200, 0, 0, 255]);
    assert_eq!(pixel(&image, 19, 19), [200, 0, 0, 255]);
    assert_eq!(pixel(&image, 20, 0), [0, 0, 0, 0]);
}

#[test]
fn see_through_rectangles_mix_with_what_is_behind_them_and_cover_one_another_in_order() {
    let mut display_list = DisplayList::new();
    fill(&mut display_list, 0.0, 0.0, BLUE);
    fill(&mut display_list, 5.0, 0.0, SEE_THROUGH_GREEN);
    fill(&mut display_list, 20.0, 0.0, BLUE);
    fill(&mut display_list, 25.0, 0.0, RED);
    let mut image = blank_image();
    ProcessorRenderer::new()
        .draw_frame(&display_list, Scale(1.0), &mut image)
        .unwrap();
    assert_eq!(pixel(&image, 2, 2), [0, 0, 200, 255]);
    assert_eq!(pixel(&image, 7, 2), [0, 100, 100, 255]);
    assert_eq!(pixel(&image, 12, 2), [0, 100, 0, 128]);
    assert_eq!(pixel(&image, 22, 2), [0, 0, 200, 255]);
    assert_eq!(pixel(&image, 27, 2), [200, 0, 0, 255]);
    assert_eq!(pixel(&image, 2, 12), [0, 0, 0, 0]);
}

#[test]
fn a_frame_replaces_the_last_one() {
    let mut first = DisplayList::new();
    fill(&mut first, 0.0, 0.0, RED);
    let mut second = DisplayList::new();
    fill(&mut second, 20.0, 0.0, RED);
    let mut image = blank_image();
    let mut renderer = ProcessorRenderer::new();
    renderer.draw_frame(&first, Scale(1.0), &mut image).unwrap();
    renderer
        .draw_frame(&second, Scale(1.0), &mut image)
        .unwrap();
    assert_eq!(pixel(&image, 5, 5), [0, 0, 0, 0]);
    assert_eq!(pixel(&image, 25, 5), [200, 0, 0, 255]);
}
