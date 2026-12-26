use drawing::{DisplayList, FrameRenderer};
use drawing_skia::{Image, ImageSize, ProcessorRenderer};
use geometry::Scale;

pub fn drawn_at_scale(display_list: &DisplayList, width: u16, height: u16, scale: f32) -> Image {
    let mut image = Image::blank(ImageSize { width, height });
    ProcessorRenderer::new()
        .draw_frame(display_list, Scale(scale), &mut image)
        .unwrap();
    image
}

pub fn drawn(display_list: &DisplayList, width: u16, height: u16) -> Image {
    drawn_at_scale(display_list, width, height, 1.0)
}

pub fn pixel(image: &Image, x: usize, y: usize) -> [u8; 4] {
    let start = (y * usize::from(image.width()) + x) * 4;
    image.premultiplied_rgba()[start..start + 4]
        .try_into()
        .unwrap()
}

pub fn largest_difference(first: &Image, second: &Image) -> u8 {
    first
        .premultiplied_rgba()
        .iter()
        .zip(second.premultiplied_rgba())
        .map(|(first, second)| first.abs_diff(*second))
        .max()
        .unwrap()
}
