use geometry::{Point, Rect, Size};
use host_ios::{Handover, TextInputAnswering, TextInputPlace, ViewOffset};

const NO_HANDOVER: Option<Handover> = None;

#[test]
fn a_place_in_the_sheet_area_is_counted_from_the_corner_of_the_sheets_view() {
    let offset = TextInputPlace::SheetArea.view_offset(1500.0);
    let caret = Rect::new(Point::new(28.0, 8352.5), Size::new(2.0, 20.0));

    assert_eq!(offset.in_view(caret.origin), (28.0, 160.5));
    assert_eq!(offset.in_app(28.0, 160.5), Point::new(28.0, 8352.5));
}

#[test]
fn a_place_in_the_app_area_lies_as_much_further_down_the_notebooks_view_as_the_notebook_is_scrolled()
 {
    let offset = TextInputPlace::AppArea.view_offset(1500.25);

    assert_eq!(offset.in_view(Point::new(20.0, 100.0)), (20.0, 1600.25));
    assert_eq!(offset.in_app(20.0, 1600.25), Point::new(20.0, 100.0));
    assert_eq!(
        offset,
        ViewOffset {
            across: 0.0,
            down: 1500.25
        }
    );
}

#[test]
fn the_notebooks_view_answers_until_the_text_input_lies_in_the_sheet() {
    let mut answering = TextInputAnswering::default();
    assert_eq!(answering.place(), TextInputPlace::AppArea);
    assert_eq!(
        answering.text_input_lies(TextInputPlace::AppArea, true),
        NO_HANDOVER
    );

    let handover = answering.text_input_lies(TextInputPlace::SheetArea, false);

    assert_eq!(
        handover,
        Some(Handover {
            from: TextInputPlace::AppArea,
            with_keyboard: false
        })
    );
    assert_eq!(answering.place(), TextInputPlace::SheetArea);
}

#[test]
fn the_keyboard_goes_with_the_text_input_to_the_sheet_and_back() {
    let mut answering = TextInputAnswering::default();

    let to_the_sheet = answering.text_input_lies(TextInputPlace::SheetArea, true);
    let back = answering.text_input_lies(TextInputPlace::AppArea, true);

    assert_eq!(
        to_the_sheet,
        Some(Handover {
            from: TextInputPlace::AppArea,
            with_keyboard: true
        })
    );
    assert_eq!(
        back,
        Some(Handover {
            from: TextInputPlace::SheetArea,
            with_keyboard: true
        })
    );
}

#[test]
fn the_notebook_gets_the_keyboard_back_that_the_platform_took_from_a_sheet_it_moved_away() {
    let mut answering = TextInputAnswering::default();
    answering.text_input_lies(TextInputPlace::SheetArea, true);

    answering.keyboard_left_with_the_sheet();
    let back = answering.text_input_lies(TextInputPlace::AppArea, false);

    assert_eq!(
        back,
        Some(Handover {
            from: TextInputPlace::SheetArea,
            with_keyboard: true
        })
    );
}

#[test]
fn a_keyboard_that_left_with_a_sheet_is_not_raised_for_text_input_started_later() {
    let mut answering = TextInputAnswering::default();
    answering.text_input_lies(TextInputPlace::SheetArea, true);
    answering.keyboard_left_with_the_sheet();
    answering.text_input_lies(TextInputPlace::AppArea, false);

    let to_the_next_sheet = answering.text_input_lies(TextInputPlace::SheetArea, false);

    assert_eq!(
        to_the_next_sheet,
        Some(Handover {
            from: TextInputPlace::AppArea,
            with_keyboard: false
        })
    );
}

#[test]
fn a_sheet_dragged_down_and_let_go_back_keeps_its_keyboard_and_leaves_none_for_later() {
    let mut answering = TextInputAnswering::default();
    answering.text_input_lies(TextInputPlace::SheetArea, true);
    answering.keyboard_left_with_the_sheet();

    answering.keyboard_came_up();
    let back = answering.text_input_lies(TextInputPlace::AppArea, false);

    assert_eq!(
        back,
        Some(Handover {
            from: TextInputPlace::SheetArea,
            with_keyboard: false
        })
    );
}
