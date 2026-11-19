use drawing_cpu::{Image, Renderer};
use host_contract::Frame;

/// Draws a frame into an image on the calling thread alone, so the same frame gives the same pixels every time.
///
/// The image is drawn at one image pixel per pixel, whatever the frame's scale, and is as many pixels wide and tall
/// as cover the frame's size.
#[must_use]
pub fn draw_image(frame: &Frame) -> Image {
    Renderer::new(0).draw(
        &frame.display_list,
        pixels_covering(frame.size.width),
        pixels_covering(frame.size.height),
    )
}

fn pixels_covering(length: f32) -> u16 {
    (0..=u16::MAX)
        .find(|pixels| f32::from(*pixels) >= length)
        .unwrap_or(u16::MAX)
}
