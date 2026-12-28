use geometry::{Point, Rect, Size};
use host_apple::{ScrollViewPlace, ScrollerHost};
use host_contract::{
    Key, KeyEvent, KeyState, Modifiers, NamedKey, ScrollerMotion, ScrollerName, SheetArea,
    TextInputRequest,
};
use host_test_apps::{
    ControlsApp, ControlsPage, POINT_IN_SHEET_CLOSE_BUTTON, POINT_IN_SHEET_FIELD, finger_tap,
};

use crate::support::{AT_START, LATER, SHEET, starting_on_a_phone};

const PAGE_FIELD: Point = Point::new(100.0, 32.0);
const OPEN_BUTTON: Point = Point::new(80.0, 80.0);

const KEYBOARD: Rect = Rect::new(Point::new(0.0, 476.0), Size::new(375.0, 336.0));
const HEIGHT_OF_SHEET_UNDER_KEYBOARD: f32 = 336.0;
const SHEET_GROWN_FOR_THE_KEYBOARD: SheetArea = SheetArea {
    size: Size::new(375.0, 536.0),
    ..SHEET
};

fn tap(host: &mut ScrollerHost<ControlsApp>, position: Point) {
    for finger in finger_tap(position) {
        host.send_pointer(finger, LATER);
    }
    lay_out(host);
}

fn lay_out(host: &mut ScrollerHost<ControlsApp>) {
    host.frame(LATER);
    host.take_text_input_requests();
    host.tell_of_keyboard_where_text_input_started(LATER);
}

fn opening_the_sheet_from_the_pages_field() -> ScrollerHost<ControlsApp> {
    let mut host = ScrollerHost::new(
        ControlsApp::new(ControlsPage::Sheet),
        starting_on_a_phone(),
        AT_START,
    );
    lay_out(&mut host);
    tap(&mut host, PAGE_FIELD);
    assert!(!host.text_input_lies_in_sheet());
    tap(&mut host, OPEN_BUTTON);
    host.take_sheet_change();
    host.set_sheet(SHEET, LATER);
    lay_out(&mut host);
    host
}

fn with_the_focus_in_the_sheets_field() -> ScrollerHost<ControlsApp> {
    let mut host = opening_the_sheet_from_the_pages_field();
    tap(&mut host, POINT_IN_SHEET_FIELD);
    host
}

fn covered_foot_of_sheet(host: &ScrollerHost<ControlsApp>) -> Option<f32> {
    host.state().sheet.map(|sheet| sheet.covered.bottom)
}

fn raise_keyboard_over_sheet(host: &mut ScrollerHost<ControlsApp>) {
    host.set_keyboard(Some(KEYBOARD), LATER);
    host.set_sheet_under_keyboard(
        SHEET_GROWN_FOR_THE_KEYBOARD,
        HEIGHT_OF_SHEET_UNDER_KEYBOARD,
        LATER,
    );
    lay_out(host);
}

#[test]
fn the_text_input_lies_in_the_sheet_while_a_field_there_has_the_focus() {
    let host = with_the_focus_in_the_sheets_field();

    assert!(host.text_input_lies_in_sheet());
}

#[test]
fn the_text_input_lies_in_the_app_area_again_once_the_app_closed_the_sheet() {
    let mut host = with_the_focus_in_the_sheets_field();

    tap(&mut host, POINT_IN_SHEET_CLOSE_BUTTON);

    assert!(!host.text_input_lies_in_sheet());
}

#[test]
fn the_text_input_lies_in_the_app_area_again_once_the_person_dismissed_the_sheet() {
    let mut host = with_the_focus_in_the_sheets_field();

    host.dismiss_sheet(LATER);
    lay_out(&mut host);

    assert!(!host.text_input_lies_in_sheet());
}

#[test]
fn the_platform_hears_that_the_caret_moved_as_the_sheets_scroller_scrolls_the_field() {
    let mut host = with_the_focus_in_the_sheets_field();
    let caret = |host: &mut ScrollerHost<ControlsApp>| {
        host.with_text_input_at(LATER, |document| document.caret_rect(0).origin.y)
    };
    let before = caret(&mut host).unwrap_or_default();

    let place = ScrollViewPlace {
        scroller: ScrollerName("page sheet"),
        scroller_offset: 30.0,
        motion: ScrollerMotion::Dragging,
    };
    host.move_scroller(place, LATER);
    host.frame(LATER);

    let told = host.take_text_input_requests();
    assert!(
        matches!(told[..], [TextInputRequest::Changed(changes)] if changes.geometry),
        "{told:?}"
    );
    let moved_up_by = before - caret(&mut host).unwrap_or_default();
    assert!((moved_up_by - 30.0).abs() < 0.01, "{moved_up_by}");
}

#[test]
fn a_keyboard_for_a_field_of_the_sheet_is_told_in_the_sheet_area_alone() {
    let mut host = with_the_focus_in_the_sheets_field();

    raise_keyboard_over_sheet(&mut host);

    assert_eq!(host.state().area.keyboard, None);
    assert_eq!(covered_foot_of_sheet(&host), Some(336.0));

    host.set_keyboard(None, LATER);
    host.set_sheet_under_keyboard(SHEET, 0.0, LATER);
    assert_eq!(host.state().area.keyboard, None);
    assert_eq!(covered_foot_of_sheet(&host), Some(34.0));
}

#[test]
fn a_keyboard_lower_than_the_home_indicator_leaves_the_sheets_foot_as_unsafe_as_it_was() {
    let mut host = with_the_focus_in_the_sheets_field();

    host.set_sheet_under_keyboard(SHEET, 20.0, LATER);

    assert_eq!(covered_foot_of_sheet(&host), Some(34.0));
}

#[test]
fn the_sheets_field_stays_above_the_keyboard_as_it_rises() {
    let mut host = with_the_focus_in_the_sheets_field();

    let feet_of_the_caret = [60.0, 120.0, 180.0].map(|height_under_keyboard| {
        host.set_sheet_under_keyboard(SHEET, height_under_keyboard, LATER);
        lay_out(&mut host);
        host.with_text_input_at(LATER, |document| {
            let caret = document.caret_rect(0);
            caret.origin.y + caret.size.height
        })
    });

    assert_eq!(
        feet_of_the_caret,
        [Some(8359.0), Some(8299.0), Some(8239.0)]
    );
}

#[test]
fn a_keyboard_up_for_the_page_is_told_in_the_app_area_until_the_sheets_field_has_the_text_input() {
    let mut host = opening_the_sheet_from_the_pages_field();
    host.set_keyboard(Some(KEYBOARD), LATER);
    host.set_sheet_under_keyboard(SHEET, 200.0, LATER);
    lay_out(&mut host);
    assert_eq!(host.state().area.keyboard, Some(KEYBOARD));
    assert_eq!(covered_foot_of_sheet(&host), Some(34.0));

    tap(&mut host, POINT_IN_SHEET_FIELD);

    assert_eq!(host.state().area.keyboard, None);
    assert_eq!(covered_foot_of_sheet(&host), Some(200.0));
}

#[test]
fn a_keyboard_still_up_once_the_app_closed_the_sheet_is_told_in_the_app_area() {
    let mut host = with_the_focus_in_the_sheets_field();
    raise_keyboard_over_sheet(&mut host);

    tap(&mut host, POINT_IN_SHEET_CLOSE_BUTTON);

    assert_eq!(host.state().sheet, None);
    assert_eq!(host.state().area.keyboard, Some(KEYBOARD));
}

#[test]
fn a_dismissed_sheets_keyboard_is_told_in_the_app_area_once_the_page_has_the_text_input() {
    let mut host = with_the_focus_in_the_sheets_field();
    raise_keyboard_over_sheet(&mut host);

    host.dismiss_sheet(LATER);
    assert_eq!(host.state().area.keyboard, None);

    lay_out(&mut host);
    assert_eq!(host.state().area.keyboard, Some(KEYBOARD));
}

#[test]
fn a_keyboard_that_moves_after_the_sheet_is_gone_brings_no_sheet_back() {
    let leave_sheet: [fn(&mut ScrollerHost<ControlsApp>); 2] = [
        |host| tap(host, POINT_IN_SHEET_CLOSE_BUTTON),
        |host| {
            host.dismiss_sheet(LATER);
            lay_out(host);
        },
    ];
    for leave in leave_sheet {
        let mut host = with_the_focus_in_the_sheets_field();
        raise_keyboard_over_sheet(&mut host);
        leave(&mut host);

        host.set_keyboard(None, LATER);

        assert_eq!(host.state().sheet, None);
        assert_eq!(host.state().area.keyboard, None);
    }
}

#[test]
fn the_sheets_scroller_scrolls_the_field_there_that_has_the_focus() {
    let mut host = with_the_focus_in_the_sheets_field();

    let scroller = host.scroller_of_text_input_in_sheet();

    assert_eq!(
        scroller.map(|scroller| scroller.name),
        Some(ScrollerName("page sheet"))
    );
}

#[test]
fn the_sheets_scroller_scrolls_its_field_also_once_the_caret_is_scrolled_out_of_sight() {
    let mut host = with_the_focus_in_the_sheets_field();
    let place = ScrollViewPlace {
        scroller: ScrollerName("page sheet"),
        scroller_offset: 186.0,
        motion: ScrollerMotion::Settled,
    };
    host.move_scroller(place, LATER);
    lay_out(&mut host);

    let scroller = host.scroller_of_text_input_in_sheet();

    assert_eq!(
        scroller.map(|scroller| (scroller.name, scroller.scroller_offset)),
        Some((ScrollerName("page sheet"), 186.0))
    );
}

#[test]
fn no_scroller_of_the_sheets_scrolls_a_field_of_the_app_area() {
    let mut host = with_the_focus_in_the_sheets_field();

    tap(&mut host, POINT_IN_SHEET_CLOSE_BUTTON);

    assert_eq!(host.scroller_of_text_input_in_sheet(), None);
}

#[test]
fn no_scroller_scrolls_the_text_once_the_focus_left_the_sheets_field() {
    let mut host = with_the_focus_in_the_sheets_field();
    let tab = KeyEvent {
        key: Key::Named(NamedKey::Tab),
        state: KeyState::Pressed,
        repeat: false,
        modifiers: Modifiers::NONE,
        text: None,
    };

    host.send_key(tab, LATER);
    host.frame(LATER);

    assert_eq!(host.take_text_input_requests(), [TextInputRequest::Stop]);
    assert_eq!(host.scroller_of_text_input_in_sheet(), None);
}
