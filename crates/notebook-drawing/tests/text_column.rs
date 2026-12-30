use geometry::Insets;
use notebook_drawing::{TextColumn, TextColumnSides, TypeSettings};

const LANDSCAPE_IPHONE: Insets = Insets {
    top: 0.0,
    right: 62.0,
    bottom: 21.0,
    left: 62.0,
};

#[test]
fn a_text_column_is_the_room_less_the_margin_at_each_side() {
    let widths = [4, 24, 48].map(|side_margin| column(402, side_margin, Insets::ZERO).text_width());

    assert_eq!(widths, [394, 354, 306]);
    assert_eq!(column(402, 4, Insets::ZERO).text_left(), 4);
}

#[test]
fn a_text_column_is_no_wider_than_the_widest_text_and_centred() {
    let column = column(874, 4, LANDSCAPE_IPHONE);

    assert_eq!((column.text_width(), column.text_left()), (544, 165));
}

#[test]
fn a_text_column_keeps_clear_of_what_the_platform_covers() {
    let column = column(600, 4, LANDSCAPE_IPHONE);

    assert_eq!((column.text_width(), column.text_left()), (476, 62));
    assert_eq!(narrow_room_beside_text(column), Some(0));
}

#[test]
fn the_room_beside_the_text_is_narrow_below_the_default_side_margin() {
    let rooms = [4, 23, 24, 48]
        .map(|side_margin| narrow_room_beside_text(column(402, side_margin, Insets::ZERO)));

    assert_eq!(rooms, [Some(4), Some(23), None, None]);
}

#[test]
fn a_column_lays_text_out_as_another_with_the_same_text_width_and_narrow_room() {
    let held_to_the_widest_text = column(600, 4, Insets::ZERO);
    let moved = TextColumn {
        left: 200.5,
        ..held_to_the_widest_text
    };
    let with_a_wider_margin = column(600, 24, Insets::ZERO);
    let with_wide_room = column(700, 4, Insets::ZERO);
    let with_the_room_covered = column(600, 4, LANDSCAPE_IPHONE);

    assert!(held_to_the_widest_text.lays_text_out_as(moved));
    assert!(held_to_the_widest_text.lays_text_out_as(with_a_wider_margin));
    assert!(!held_to_the_widest_text.lays_text_out_as(with_the_room_covered));
    assert!(with_wide_room.lays_text_out_as(column(800, 4, Insets::ZERO)));
}

#[test]
fn a_column_lays_text_out_otherwise_where_only_its_narrow_room_differs() {
    let beside_the_edge = column(552, 4, Insets::ZERO);
    let with_wide_room = column(700, 4, Insets::ZERO);

    assert_eq!(beside_the_edge.text_width(), 544);
    assert_eq!(with_wide_room.text_width(), 544);
    assert!(!beside_the_edge.lays_text_out_as(with_wide_room));
}

fn narrow_room_beside_text(column: TextColumn) -> Option<u16> {
    let environment = column.text_layout_environment(TypeSettings::at_text_size(17));
    environment.narrow_room_beside_text
}

fn column(width: u16, side_margin: u16, covered: Insets) -> TextColumn {
    TextColumn::whole_area(width, 544, TextColumnSides::clear_of(covered, side_margin))
}

#[test]
fn text_fills_a_narrow_column_but_for_a_side_margin_on_each_side() {
    let column = TextColumn::whole_area(390, 700, TextColumnSides::DEFAULT);
    assert_eq!(column.text_width(), 342);
    assert_eq!(column.text_left(), 24);
}

#[test]
fn text_at_its_widest_lies_in_the_middle_of_a_wide_column_on_a_whole_pixel() {
    let column = TextColumn {
        left: 200.5,
        width: 1001,
        widest_text: 700,
        sides: TextColumnSides::DEFAULT,
    };
    assert_eq!(column.text_width(), 700);
    assert_eq!(column.text_left(), 351);
}
