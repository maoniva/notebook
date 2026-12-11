use std::sync::Arc;

use drawing::{Colour, DisplayItem, DisplayList, FontData, Glyph, GlyphRun};
use geometry::{Point, Rect, Size};

const fn square(at: f32) -> DisplayItem {
    DisplayItem::FillRect {
        rect: Rect::new(Point::new(at, at), Size::new(10.0, 10.0)),
        colour: Colour::opaque(0, 0, 0),
    }
}

fn list_of(items: impl IntoIterator<Item = DisplayItem>) -> DisplayList {
    let mut list = DisplayList::new();
    for item in items {
        list.push(item);
    }
    list
}

#[test]
fn a_clone_copies_no_item() {
    let list = list_of([square(0.0), square(20.0)]);

    let clone = list.clone();

    assert_eq!(clone.items().as_ptr(), list.items().as_ptr());
}

#[test]
fn an_item_added_to_a_clone_is_not_in_the_list_it_was_cloned_from() {
    let list = list_of([square(0.0)]);
    let mut clone = list.clone();

    clone.push(square(20.0));

    assert_eq!(
        (list.items(), clone.items()),
        (&[square(0.0)][..], &[square(0.0), square(20.0)][..])
    );
}

#[test]
fn every_item_of_another_list_added_to_an_empty_one_is_shared_with_it() {
    let list = list_of([square(0.0), square(20.0)]);
    let mut taking = DisplayList::new();

    taking.push_all_of(&list);

    assert_eq!(taking.items().as_ptr(), list.items().as_ptr());
}

#[test]
fn every_item_of_another_list_is_added_in_front_of_those_already_there() {
    let mut taking = list_of([square(0.0)]);

    taking.push_all_of(&list_of([square(20.0), square(40.0)]));

    assert_eq!(taking.items(), [square(0.0), square(20.0), square(40.0)]);
}

#[test]
fn room_made_in_a_clone_takes_items_without_moving_and_leaves_the_list_it_was_cloned_from_alone() {
    let list = list_of([square(0.0)]);
    let mut clone = list.clone();

    clone.make_room_for(2);
    let room = clone.items().as_ptr();
    clone.push(square(20.0));
    clone.push(square(40.0));

    assert_eq!(clone.items().as_ptr(), room);
    assert_eq!(
        (list.items(), clone.items()),
        (
            &[square(0.0)][..],
            &[square(0.0), square(20.0), square(40.0)][..]
        )
    );
}

#[test]
fn room_for_no_more_items_leaves_an_empty_list_as_it_was() {
    let mut list = DisplayList::new();

    list.make_room_for(0);

    assert_eq!(list, DisplayList::new());
}

#[test]
fn a_list_with_room_and_no_items_equals_an_empty_one() {
    let mut list = DisplayList::new();

    list.make_room_for(3);

    assert_eq!(list, DisplayList::new());
}

#[test]
fn a_clone_of_a_glyph_run_copies_no_glyph() {
    let run = GlyphRun {
        font: FontData::new(Arc::new([]), 0),
        font_size: 15.0,
        normalized_coords: Vec::new(),
        colour: Colour::opaque(0, 0, 0),
        origin: Point::new(0.0, 0.0),
        glyphs: [Glyph {
            id: 1,
            place: Point::new(0.0, 0.0),
        }]
        .into(),
        label: None,
    };

    let clone = run.clone();

    assert_eq!(clone.glyphs.as_ptr(), run.glyphs.as_ptr());
}
