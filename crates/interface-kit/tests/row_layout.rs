use geometry::{Point, Rect, Size};

use crate::support::row_of;

#[test]
fn a_row_of_three_buttons_is_three_controls_and_two_gaps_wide_inside_its_padding() {
    let mut row = row_of(&["B", "I", "U"]);
    row.place_at(Point::new(100.0, 50.0));
    assert_eq!(
        row.rect(),
        Rect::new(Point::new(100.0, 50.0), Size::new(92.0, 36.0))
    );
}

#[test]
fn each_control_of_a_row_sits_after_the_one_before_and_a_gap() {
    let mut row = row_of(&["B", "I", "U"]);
    row.place_at(Point::new(100.0, 50.0));
    let rects: Vec<Rect> = (0..3)
        .map(|index| row.control_rect(index).unwrap())
        .collect();
    assert_eq!(
        rects,
        [
            Rect::new(Point::new(105.0, 55.0), Size::new(26.0, 26.0)),
            Rect::new(Point::new(133.0, 55.0), Size::new(26.0, 26.0)),
            Rect::new(Point::new(161.0, 55.0), Size::new(26.0, 26.0)),
        ]
    );
    assert_eq!(row.control_rect(3), None);
}

#[test]
fn a_row_sized_before_it_is_placed_can_be_centred_by_its_size() {
    let row = row_of(&["B", "I"]);
    assert_eq!(row.size(), Size::new(64.0, 36.0));
}

#[test]
fn a_point_hits_the_control_whose_rectangle_holds_it() {
    let mut row = row_of(&["B", "I", "U"]);
    row.place_at(Point::new(100.0, 50.0));
    assert_eq!(row.control_at(Point::new(105.0, 55.0)), Some(0));
    assert_eq!(row.control_at(Point::new(130.9, 80.9)), Some(0));
    assert_eq!(row.control_at(Point::new(133.0, 70.0)), Some(1));
    assert_eq!(row.control_at(Point::new(186.0, 60.0)), Some(2));
}

#[test]
fn a_point_in_the_gap_or_the_padding_hits_the_row_but_no_control() {
    let mut row = row_of(&["B", "I", "U"]);
    row.place_at(Point::new(100.0, 50.0));
    for point in [
        Point::new(132.0, 60.0),
        Point::new(102.0, 60.0),
        Point::new(150.0, 52.0),
    ] {
        assert_eq!(row.control_at(point), None, "{point:?}");
        assert!(row.contains(point), "{point:?}");
    }
}

#[test]
fn a_point_outside_the_row_hits_nothing() {
    let mut row = row_of(&["B", "I", "U"]);
    row.place_at(Point::new(100.0, 50.0));
    for point in [
        Point::new(99.9, 60.0),
        Point::new(192.0, 60.0),
        Point::new(150.0, 86.0),
        Point::new(150.0, 49.0),
    ] {
        assert_eq!(row.control_at(point), None, "{point:?}");
        assert!(!row.contains(point), "{point:?}");
    }
}
