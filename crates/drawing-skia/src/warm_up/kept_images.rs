use drawing::{Colour, DisplayItem, DisplayList, Group, Layer};
use geometry::{Point, Rect, Scale, Scaling, Size, Turn, Vector};

const SIDE_IN_DEVICE_PIXELS: f32 = 16.0;

/// The display lists that compose one small layer group from its kept image in each way a frame does: whole, cut by a
/// clip on whole device pixels at `scale`, crossed by a clip's rounded corner, faded, moved by part of a device pixel,
/// scaled, and turned.
pub fn kept_images_composed_each_way(scale: Scale) -> Vec<DisplayList> {
    let side = SIDE_IN_DEVICE_PIXELS / scale.0;
    let middle = Point::new(side / 2.0, side / 2.0);
    let group = small_layer_group(side);
    let half = Rect::new(Point::default(), Size::new(side / 2.0, side));
    let corner_on_it = Rect::new(middle, Size::new(side * 2.0, side * 2.0));
    let part_of_a_device_pixel = Vector::new(0.5 / scale.0, 0.5 / scale.0);
    vec![
        alone(DisplayItem::Group(group.clone())),
        clipped(half, 0.0, group.clone()),
        clipped(corner_on_it, side / 2.0, group.clone()),
        alone(DisplayItem::Group(group.clone().faded(128))),
        alone(DisplayItem::Group(
            group.clone().moved(part_of_a_device_pixel),
        )),
        alone(DisplayItem::Group(
            group.clone().scaled(Scaling::new(middle, 0.75)),
        )),
        alone(DisplayItem::Group(group.turned(Turn::new(middle, 30.0)))),
    ]
}

fn small_layer_group(side: f32) -> Group {
    let covered = Rect::new(Point::default(), Size::new(side, side));
    Group::new(alone(DisplayItem::FillRect {
        rect: covered,
        colour: Colour::WHITE,
    }))
    .layered(Layer {
        key: 0,
        content_number: 0,
        covered,
    })
}

fn clipped(rect: Rect, corner_radius: f32, group: Group) -> DisplayList {
    alone(DisplayItem::Clip {
        rect,
        corner_radius,
        items: alone(DisplayItem::Group(group)),
    })
}

fn alone(item: DisplayItem) -> DisplayList {
    let mut alone = DisplayList::new();
    alone.push(item);
    alone
}
