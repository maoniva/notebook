use notebook_drawing::TextColumn;

#[test]
fn text_fills_a_narrow_column_but_for_a_side_margin_on_each_side() {
    let column = TextColumn::whole_area(390, 700);
    assert_eq!(column.text_width(), 342);
    assert_eq!(column.text_left(), 24);
}

#[test]
fn text_at_its_widest_lies_in_the_middle_of_a_wide_column_on_a_whole_pixel() {
    let column = TextColumn {
        left: 200.5,
        width: 1001,
        widest_text: 700,
    };
    assert_eq!(column.text_width(), 700);
    assert_eq!(column.text_left(), 351);
}
