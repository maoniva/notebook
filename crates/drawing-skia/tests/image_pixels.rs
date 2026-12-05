use drawing_skia::{Image, ImageSize};

const TWO_BY_ONE: ImageSize = ImageSize {
    width: 2,
    height: 1,
};

fn decoded_png(png_bytes: &[u8]) -> (u32, u32, Vec<u8>) {
    let mut reader = png::Decoder::new(std::io::Cursor::new(png_bytes))
        .read_info()
        .unwrap();
    let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
    let frame = reader.next_frame(&mut pixels).unwrap();
    assert_eq!(
        (frame.color_type, frame.bit_depth),
        (png::ColorType::Rgba, png::BitDepth::Eight)
    );
    pixels.truncate(frame.buffer_size());
    (frame.width, frame.height, pixels)
}

#[test]
fn image_from_pixels_keeps_them_row_by_row() {
    let top_row = [255, 0, 0, 255, 0, 255, 0, 255];
    let bottom_row = [0, 0, 255, 255, 10, 20, 30, 40];
    let pixels = [top_row, bottom_row].concat();
    let image = Image::from_premultiplied_rgba(
        ImageSize {
            width: 2,
            height: 2,
        },
        &pixels,
    )
    .unwrap();
    assert_eq!((image.width(), image.height()), (2, 2));
    assert_eq!(image.premultiplied_rgba(), &pixels);
}

#[test]
fn image_from_too_few_pixels_is_none() {
    assert!(Image::from_premultiplied_rgba(TWO_BY_ONE, &[0; 4]).is_none());
}

#[test]
fn image_from_too_many_pixels_is_none() {
    assert!(Image::from_premultiplied_rgba(TWO_BY_ONE, &[0; 12]).is_none());
}

#[test]
fn a_png_holds_an_opaque_pixel_as_it_is_and_a_clear_one_as_zeros() {
    let image = Image::from_premultiplied_rgba(TWO_BY_ONE, &[10, 20, 30, 255, 0, 0, 0, 0]).unwrap();
    assert_eq!(
        decoded_png(&image.into_png()),
        (2, 1, vec![10, 20, 30, 255, 0, 0, 0, 0])
    );
}

#[test]
fn a_png_holds_a_translucent_pixel_unpremultiplied_to_the_nearest_value() {
    let image = Image::from_premultiplied_rgba(TWO_BY_ONE, &[64, 32, 0, 128, 1, 2, 0, 3]).unwrap();
    assert_eq!(
        decoded_png(&image.into_png()),
        (2, 1, vec![128, 64, 0, 128, 85, 170, 0, 3])
    );
}
