mod items_alone;
mod kept_images;
#[cfg(feature = "metal")]
mod metal;
#[cfg(feature = "vulkan")]
mod vulkan;

#[cfg(feature = "metal")]
pub use metal::warm_up_like_texture;
#[cfg(feature = "vulkan")]
pub use vulkan::{CompiledProgram, SwapchainFrame, compiled_programs, warm_up_like_swapchain};

use items_alone::one_of_each_kind_alone;
use kept_images::kept_images_composed_each_way;

use crate::LayerGroupDrawing;

/// A display list a warm-up draws, and how its layer groups are drawn.
pub struct ListToWarmUpWith {
    pub display_list: drawing::DisplayList,
    pub layer_group_drawing: LayerGroupDrawing,
}

/// The display lists a warm-up draws, in order, each drawn and flushed apart from the others: one list of
/// `display_list` whole with a copy cut by a clip on whole pixels, since Ganesh compiles a draw such a clip cuts apart
/// from the same draw whole; the whole list moved by a device pixel, since Ganesh compiles a draw on a moved canvas
/// apart from the same draw on one that is not, as a circle inside a rounded clip; one item of each kind alone,
/// since Ganesh compiles a draw batched with others apart from the same draw alone; and a layer group drawn from its kept
/// image, each way one is composed, since drawing an image is a program of its own.
pub fn lists_to_warm_up_with(
    display_list: &drawing::DisplayList,
    size: drawing::FrameSize,
    scale: geometry::Scale,
) -> Vec<ListToWarmUpWith> {
    let mut lists = vec![
        drawn_whole_and_cut_by_a_scissor(display_list, size, scale),
        moved_by_a_device_pixel(display_list, scale),
    ];
    lists.extend(one_of_each_kind_alone(display_list, scale));
    let drawn = |layer_group_drawing| {
        move |display_list| ListToWarmUpWith {
            display_list,
            layer_group_drawing,
        }
    };
    let from_kept_images = kept_images_composed_each_way(scale);
    lists
        .into_iter()
        .map(drawn(LayerGroupDrawing::StraightThrough))
        .chain(
            from_kept_images
                .into_iter()
                .map(drawn(LayerGroupDrawing::FromKeptImages)),
        )
        .collect()
}

fn moved_by_a_device_pixel(
    display_list: &drawing::DisplayList,
    scale: geometry::Scale,
) -> drawing::DisplayList {
    use drawing::{DisplayItem, DisplayList, Group};
    let device_pixel_length = geometry::pixels_from_device(1.0, f64::from(scale.0));
    let offset = geometry::Vector::new(device_pixel_length, device_pixel_length);
    let mut moved = DisplayList::new();
    for item in display_list.items() {
        moved.push(match item {
            DisplayItem::Group(group) => DisplayItem::Group(Group {
                offset: group.offset.plus(offset),
                ..group.clone()
            }),
            other => {
                let mut alone = DisplayList::new();
                alone.push(other.clone());
                DisplayItem::Group(Group::new(alone).moved(offset))
            }
        });
    }
    moved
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
