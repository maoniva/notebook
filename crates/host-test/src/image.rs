use drawing::FrameRenderer;
use drawing_vello::{Image, ImageSize, ProcessorRenderer};
use geometry::{Scale, whole_pixels_covering, whole_pixels_u16};
use host_contract::Frame;

/// Draws a frame into an image on the calling thread alone, so the same frame gives the same pixels every time.
///
/// The image is drawn at one image pixel per pixel, whatever the frame's scale, and is as many pixels wide and tall
/// as cover the frame's size.
#[must_use]
pub fn draw_image(frame: &Frame) -> Image {
    let mut image = Image::blank(ImageSize {
        width: whole_pixels_u16(whole_pixels_covering(frame.size.width)),
        height: whole_pixels_u16(whole_pixels_covering(frame.size.height)),
    });
    let Ok(()) = ProcessorRenderer::new().draw_frame(&frame.display_list, Scale(1.0), &mut image);
    image
}
