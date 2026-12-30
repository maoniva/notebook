use drawing::{Colour, DisplayItem, DisplayList, Group, Layer};
use geometry::{Point, Rect, Scaling, Size, Turn, Vector};

const AROUND: Rect = Rect::new(Point::new(1.0, 2.0), Size::new(30.0, 40.0));

fn fill_of(colour: Colour) -> DisplayList {
    let mut items = DisplayList::new();
    items.push(DisplayItem::FillRect {
        rect: AROUND,
        colour,
    });
    items
}

#[test]
fn a_clip_holding_other_items_keeps_its_rectangle_and_corners() {
    let clip_of = |items| DisplayItem::Clip {
        rect: AROUND,
        corner_radius: 5.0,
        items,
    };

    let holding = clip_of(fill_of(Colour::BLACK)).holding(fill_of(Colour::WHITE));

    assert_eq!(holding, clip_of(fill_of(Colour::WHITE)));
}

#[test]
fn a_group_holding_other_items_keeps_its_place_scaling_turn_opacity_and_layer() {
    let group_of = |items| {
        DisplayItem::Group(Group {
            offset: Vector::new(3.0, 4.0),
            scaling: Scaling::new(Point::new(5.0, 6.0), 0.5),
            turn: Turn::new(Point::new(7.0, 8.0), 20.0),
            opacity: 100,
            layer: Some(Layer {
                key: 9,
                content_number: 10,
                covered: AROUND,
            }),
            items,
        })
    };

    let holding = group_of(fill_of(Colour::BLACK)).holding(fill_of(Colour::WHITE));

    assert_eq!(holding, group_of(fill_of(Colour::WHITE)));
}
