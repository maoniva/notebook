use drawing::DisplayList;
use drawing_skia::{Image, ProcessorRenderer};
use geometry::Scale;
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
    let over_selection = frame
        .display_list
        .split_at_slots()
        .around_selection_views()
        .map_or_else(DisplayList::new, |(_, over)| over);
    draw_list_at(frame, &over_selection, Scale(1.0))
}

fn draw_at(frame: &Frame, scale: Scale) -> Image {
    draw_list_at(frame, &frame.display_list, scale)
}

fn draw_list_at(frame: &Frame, display_list: &DisplayList, scale: Scale) -> Image {
    ProcessorRenderer::new().draw_new_image(display_list, frame.size, scale)
}
