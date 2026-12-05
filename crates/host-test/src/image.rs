use drawing::{DisplayList, FrameRenderer};
use drawing_skia::{Image, ImageSize, ProcessorRenderer};
use geometry::{Scale, whole_pixels_covering, whole_pixels_u16};
use host_contract::Frame;

/// Draws a frame into an image with Skia's processor target, on the calling thread alone, so the same frame gives the same pixels every time.
///
/// It draws the display list, and over it what goes over the selection, as a host with no views of its own between
/// them shows it. The image is drawn at one image pixel per pixel, whatever the frame's scale, and is as many
/// pixels wide and tall as cover the frame's size.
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

/// Draws only what a frame gives to go over the selection (`Frame::over_selection`) into a clear image.
///
/// It is drawn at one image pixel per pixel, as the layer a host lays over its own selection shows it.
#[must_use]
pub fn draw_over_selection_image(frame: &Frame) -> Image {
    draw_list_at(frame, &frame.over_selection, Scale(1.0))
}

fn draw_at(frame: &Frame, scale: Scale) -> Image {
    let mut whole = frame.display_list.clone();
    for item in frame.over_selection.items() {
        whole.push(item.clone());
    }
    draw_list_at(frame, &whole, scale)
}

fn draw_list_at(frame: &Frame, display_list: &DisplayList, scale: Scale) -> Image {
    let mut image = Image::blank(ImageSize {
        width: whole_pixels_u16(whole_pixels_covering(frame.size.width * scale.0)),
        height: whole_pixels_u16(whole_pixels_covering(frame.size.height * scale.0)),
    });
    let drawn = ProcessorRenderer::new().draw_frame(display_list, scale, &mut image);
    if let Err(not_drawable) = drawn {
        assert!(
            image.premultiplied_rgba().is_empty(),
            "an image of {} by {} pixels must be drawable: {not_drawable}",
            image.width(),
            image.height()
        );
    }
    image
}
