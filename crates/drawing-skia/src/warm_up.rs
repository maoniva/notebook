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

fn moved_by_a_device_pixel(
    display_list: &drawing::DisplayList,
    scale: geometry::Scale,
) -> drawing::DisplayList {
    use drawing::{DisplayItem, DisplayList, Group};
    let device_pixel = 1.0 / scale.0;
    let by = geometry::Vector::new(device_pixel, device_pixel);
    let mut moved = DisplayList::new();
    for item in display_list.items() {
        moved.push(match item {
            DisplayItem::Group(group) => DisplayItem::Group(Group {
                offset: group.offset.plus(by),
                ..group.clone()
            }),
            other => {
                let mut alone = DisplayList::new();
                alone.push(other.clone());
                DisplayItem::Group(Group::new(alone).moved(by))
            }
        });
    }
    moved
}

fn drawn_apart(
    display_list: &drawing::DisplayList,
    scale: geometry::Scale,
) -> Vec<drawing::DisplayList> {
    let mut drawn_apart = vec![moved_by_a_device_pixel(display_list, scale)];
    drawn_apart.extend(one_of_each_kind_alone(display_list, scale));
    drawn_apart
}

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
