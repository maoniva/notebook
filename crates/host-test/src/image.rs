use drawing::FrameRenderer;
use drawing_vello::{Image, ImageSize, ProcessorRenderer};
use geometry::Scale;
use host_contract::Frame;

/// Draws a frame into an image on the calling thread alone, so the same frame gives the same pixels every time.
///
/// The image is drawn at one image pixel per pixel, whatever the frame's scale, and is as many pixels wide and tall
/// as cover the frame's size.
#[must_use]
pub fn draw_image(frame: &Frame) -> Image {
    let mut image = Image::blank(ImageSize {
        width: pixels_covering(frame.size.width),
        height: pixels_covering(frame.size.height),
    });
    let Ok(()) = ProcessorRenderer::new(0).draw_frame(&frame.display_list, Scale(1.0), &mut image);
    image
}

fn pixels_covering(length: f32) -> u16 {
    (0..=u16::MAX)
        .find(|pixels| f32::from(*pixels) >= length)
        .unwrap_or(u16::MAX)
}
