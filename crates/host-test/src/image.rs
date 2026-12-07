use drawing::{DisplayList, FrameRenderer};
use drawing_skia::{Image, ImageSize, ProcessorRenderer};
use geometry::{Scale, whole_pixels_covering, whole_pixels_u16};
use host_contract::Frame;

/// Draws a frame into an image with Skia's processor target, on the calling thread alone, so the same frame gives the same pixels every time.
///
/// It draws the display list whole, as a host with no views of its own between the stretches of its slots shows it. The image is drawn at one image pixel per pixel, whatever the frame's scale, and is as many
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

/// Draws only what a frame draws after its slot for the platform's selection views into a clear image.
///
/// These are the stretches a host draws onto the layer it lays over its own selection: nothing when the frame has no
/// such slot.
///
/// It is drawn at one image pixel per pixel.
#[must_use]
pub fn draw_over_selection_image(frame: &Frame) -> Image {
    let split = frame.display_list.split_at_slots();
    let over_selection = split
        .selection_views_slot()
        .map_or_else(DisplayList::new, |slot| {
            split.joined(slot + 1..split.stretches.len())
        });
    draw_list_at(frame, &over_selection, Scale(1.0))
}

fn draw_at(frame: &Frame, scale: Scale) -> Image {
    draw_list_at(frame, &frame.display_list, scale)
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
