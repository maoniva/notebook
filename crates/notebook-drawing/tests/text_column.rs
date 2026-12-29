use geometry::Insets;
use notebook_drawing::{TextColumn, TextColumnSides};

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
    assert_eq!(column.narrow_room_beside_text(), Some(0));
}

#[test]
fn the_room_beside_the_text_is_narrow_below_the_default_side_margin() {
    let rooms = [4, 23, 24, 48]
        .map(|side_margin| column(402, side_margin, Insets::ZERO).narrow_room_beside_text());

    assert_eq!(rooms, [Some(4), Some(23), None, None]);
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
