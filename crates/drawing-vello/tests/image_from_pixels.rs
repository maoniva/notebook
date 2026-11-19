use drawing_vello::{Image, ImageSize};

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
    assert_eq!(image.skipped_glyph_count(), 0);
}

#[test]
fn image_from_too_few_pixels_is_none() {
    let image = Image::from_premultiplied_rgba(
        ImageSize {
            width: 2,
            height: 2,
        },
        &[0; 12],
    );
    assert!(image.is_none());
}
