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
    draw_at(frame, Scale(1.0))
}

/// Draws a frame into an image as a screen of the frame's scale shows it, at one image pixel per device pixel, on
/// the calling thread alone.
///
/// The image is as many device pixels wide and tall as cover the frame's size at its scale.
#[must_use]
pub fn draw_device_image(frame: &Frame) -> Image {
    draw_at(frame, frame.scale)
}

fn draw_at(frame: &Frame, scale: Scale) -> Image {
    let mut image = Image::blank(ImageSize {
        width: whole_pixels_u16(whole_pixels_covering(frame.size.width * scale.0)),
        height: whole_pixels_u16(whole_pixels_covering(frame.size.height * scale.0)),
    });
    let Ok(()) = ProcessorRenderer::new().draw_frame(&frame.display_list, scale, &mut image);
    image
}
