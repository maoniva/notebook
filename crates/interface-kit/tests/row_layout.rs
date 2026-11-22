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

const fn row_of_items(items: Vec<interface_kit::RowItem>) -> interface_kit::Row {
    let mut row = interface_kit::Row::of_items(items, interface_kit::Theme::LIGHT);
    row.place_at(Point::new(100.0, 50.0));
    row
}

#[test]
fn a_divider_takes_a_line_and_room_on_each_side_and_segments_sit_side_by_side_after_a_lead() {
    use interface_kit::{Button, RowItem, Theme};
    let mut fonts = text_layout::Fonts::bundled();
    let theme = Theme::LIGHT;
    let row = row_of_items(vec![
        RowItem::Control(Button::lettered(
            &mut fonts,
            "Bold",
            interface_kit::Letters {
                text: "B",
                style: text_layout::TextStyle::BOLD,
            },
            &theme,
        )),
        RowItem::Divider,
        RowItem::Control(Button::segment(&mut fonts, "Large Heading", "T1", &theme)),
        RowItem::Control(Button::segment(&mut fonts, "Small Heading", "T2", &theme)),
        RowItem::Control(Button::segment(&mut fonts, "Body", "Aa", &theme)),
        RowItem::Divider,
    ]);
    assert_eq!(row.content_width(), 149.0);
    let rects: Vec<Rect> = (0..4).filter_map(|index| row.control_rect(index)).collect();
    assert_eq!(
        rects,
        [
            Rect::new(Point::new(105.0, 55.0), Size::new(26.0, 26.0)),
            Rect::new(Point::new(145.0, 55.0), Size::new(30.0, 26.0)),
            Rect::new(Point::new(175.0, 55.0), Size::new(30.0, 26.0)),
            Rect::new(Point::new(205.0, 55.0), Size::new(30.0, 26.0)),
        ]
    );
}

#[test]
fn a_worded_control_is_as_wide_as_its_word_and_ten_on_each_side() {
    use interface_kit::{Button, RowItem, Theme};
    let mut fonts = text_layout::Fonts::bundled();
    let row = row_of_items(vec![RowItem::Control(Button::worded(
        &mut fonts,
        "Select All",
        &Theme::LIGHT.for_pointer(host_contract::PointerKind::Finger),
    ))]);
    assert_eq!(row.control_rect(0).map(|rect| rect.size.width), Some(88.0));
}

#[test]
fn a_finger_s_row_is_fifty_tall_with_controls_of_thirty_eight() {
    let mut fonts = text_layout::Fonts::bundled();
    let theme = interface_kit::Theme::LIGHT.for_pointer(host_contract::PointerKind::Finger);
    let buttons = ["B", "I"]
        .iter()
        .map(|label| {
            interface_kit::Button::lettered(
                &mut fonts,
                label,
                interface_kit::Letters {
                    text: label,
                    style: text_layout::TextStyle::PLAIN,
                },
                &theme,
            )
        })
        .collect();
    let row = interface_kit::Row::new(buttons, theme);
    assert_eq!(row.size(), Size::new(90.0, 50.0));
    assert_eq!(
        row.control_rect(1),
        Some(Rect::new(Point::new(46.0, 6.0), Size::new(38.0, 38.0)))
    );
}
