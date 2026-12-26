use drawing::{Colour, DisplayItem, DisplayList, FrameSize, Group};
use drawing_skia::Image;
use geometry::{Point, Scale, Scaling, Turn, Vector};

use crate::display_lists::{fill, list, rect};
use crate::drawn::largest_difference;
use crate::every_kind_of_item::{every_kind_of_item, fonts};

/// How many device pixels wide and tall the frame of a faded item is drawn.
pub const FADED_ITEM_SIZE: FrameSize = FrameSize {
    width: 96,
    height: 96,
};

const INK: Colour = Colour::opaque(200, 0, 0);
const UNSEEN: Colour = Colour {
    alpha: 0,
    ..Colour::WHITE
};

struct Placement {
    name: &'static str,
    turned_by: f32,
    scaled_by: f32,
    moved_by: Vector,
    device_scale: Scale,
}

const UNTURNED: [Placement; 2] = [
    Placement {
        name: "on whole device pixels",
        turned_by: 0.0,
        scaled_by: 1.0,
        moved_by: Vector::new(8.0, 8.0),
        device_scale: Scale(1.0),
    },
    Placement {
        name: "between device pixels, scaled",
        turned_by: 0.0,
        scaled_by: 0.83,
        moved_by: Vector::new(3.3, 5.7),
        device_scale: Scale(1.5),
    },
];
const TURNED: [Placement; 2] = [
    Placement {
        name: "turned by 7",
        turned_by: 7.0,
        scaled_by: 1.0,
        moved_by: Vector::new(8.0, 8.0),
        device_scale: Scale(1.0),
    },
    Placement {
        name: "turned by 45",
        turned_by: 45.0,
        scaled_by: 1.0,
        moved_by: Vector::new(8.0, 8.0),
        device_scale: Scale(1.0),
    },
];

/// Fails unless `draw` draws each kind of item faded alone as it does faded beside an unseen item far larger than the
/// frame, in each placement.
///
/// A rounded rectangle is only unturned, and no item is turned between device pixels: Skia smooths turned curves by
/// where their texture lies, so they differ however far the bounds reach past them (`docs/not-yet.md`).
pub fn assert_faded_items_draw_alike_beside_an_unseen_item(
    mut draw: impl FnMut(&DisplayList, Scale) -> Image,
) {
    let mut unlike = Vec::new();
    for (name, item) in named_items() {
        let turned: &[Placement] = match item {
            DisplayItem::FillRoundedRect { .. } => &[],
            _ => &TURNED,
        };
        for placement in UNTURNED.iter().chain(turned) {
            let unseen = fill(rect(-2000.0, -2000.0, 4000.0, 4000.0), UNSEEN);
            let alone = faded(list([item.clone()]), placement);
            let beside_the_unseen = faded(list([item.clone(), unseen]), placement);
            let difference = largest_difference(
                &draw(&alone, placement.device_scale),
                &draw(&beside_the_unseen, placement.device_scale),
            );
            if difference > 0 {
                unlike.push((name.clone(), placement.name, difference));
            }
        }
    }
    assert_eq!(unlike, []);
}

fn named_items() -> Vec<(String, DisplayItem)> {
    let every_kind = every_kind_of_item(&fonts())
        .into_items()
        .into_iter()
        .enumerate()
        .map(|(number, item)| (format!("item {number} of every kind of item"), item));
    let thin = (
        "a rectangle thinner than a device pixel".to_owned(),
        fill(rect(10.3, 10.6, 20.4, 0.4), INK),
    );
    let rounded = (
        "a rounded rectangle with its edges between device pixels".to_owned(),
        DisplayItem::FillRoundedRect {
            rect: rect(12.3, 14.6, 20.4, 12.2),
            corner_radius: 6.0,
            colour: INK,
        },
    );
    every_kind.chain([thin, rounded]).collect()
}

fn faded(items: DisplayList, placement: &Placement) -> DisplayList {
    let middle = Point::new(24.0, 24.0);
    list([DisplayItem::Group(
        Group::new(items)
            .scaled(Scaling::new(middle, placement.scaled_by))
            .turned(Turn::new(middle, placement.turned_by))
            .moved(placement.moved_by)
            .faded(200),
    )])
}
