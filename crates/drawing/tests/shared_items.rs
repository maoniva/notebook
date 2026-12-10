use drawing::{Colour, DisplayItem, DisplayList};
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
