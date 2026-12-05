mod items_alone;
#[cfg(feature = "metal")]
mod metal;
#[cfg(feature = "vulkan")]
mod vulkan;

#[cfg(feature = "metal")]
pub use metal::warm_up_like_texture;
#[cfg(feature = "vulkan")]
pub use vulkan::{CompiledProgram, SwapchainFrame, compiled_programs, warm_up_like_swapchain};

use items_alone::one_of_each_kind_alone;

fn drawn_whole_and_cut_by_a_scissor(
    display_list: &drawing::DisplayList,
    size: drawing::FrameSize,
    scale: geometry::Scale,
) -> drawing::DisplayList {
    use geometry::{Point, Rect, Size};
    let third_of = |device_pixels: u16| (f32::from(device_pixels) / 3.0).round() / scale.0;
    let (width, height) = (third_of(size.width), third_of(size.height));
    let mut drawn_whole_and_cut = display_list.clone();
    drawn_whole_and_cut.push(drawing::DisplayItem::Clip {
        rect: Rect::new(Point::new(width, height), Size::new(width, height)),
        corner_radius: 0.0,
        items: display_list.clone(),
    });
    drawn_whole_and_cut
}
