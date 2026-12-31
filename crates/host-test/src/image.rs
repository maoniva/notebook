use drawing::{DisplayItem, DisplayList, FrameRenderer, PlatformView};
use drawing_skia::{Image, ImageSize, ProcessorRenderer};
use geometry::{Scale, whole_pixels_covering, whole_pixels_u16};
use host_contract::Frame;

/// Draws a frame into an image with Skia's processor target, on the calling thread alone, so the same frame gives the
/// same pixels every time.
///
/// It draws the display list whole, as a host that lays no views of the platform's at its slots shows it. The image is
/// drawn at one image pixel per pixel, whatever the frame's scale, and is as many pixels wide and tall as cover the
/// frame's size.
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
/// That is all that comes after the slot, whether or not it meets the views, so a host may draw some of it under them:
/// nothing when the frame has no such slot.
///
/// It is drawn at one image pixel per pixel.
#[must_use]
pub fn draw_over_selection_image(frame: &Frame) -> Image {
    let over_selection = drawn_after_selection_views(&frame.display_list).unwrap_or_default();
    draw_list_at(frame, &over_selection, Scale(1.0))
}

fn drawn_after_selection_views(list: &DisplayList) -> Option<DisplayList> {
    let is_selection_views = |item: &DisplayItem| matches!(item, DisplayItem::PlatformViewSlot(slot) if slot.view == PlatformView::SelectionViews);
    let mut items = list.items().iter();
    let mut after = items.find_map(|item| {
        if is_selection_views(item) {
            return Some(DisplayList::new());
        }
        let held = drawn_after_selection_views(item.held_items()?)?;
        let mut rest_of_item = DisplayList::new();
        rest_of_item.push(item.holding(held));
        Some(rest_of_item)
    })?;
    for item in items {
        after.push(item.clone());
    }
    Some(after)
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
