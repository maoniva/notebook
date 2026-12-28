use geometry::Point;
use host_apple::{ScrollViewPlace, ScrollerHost};
use host_contract::{ScrollerMotion, ScrollerName, TextInputRequest};
use host_test_apps::{
    ControlsApp, ControlsPage, POINT_IN_SHEET_CLOSE_BUTTON, POINT_IN_SHEET_FIELD, finger_tap,
};

use crate::support::{AT_START, LATER, SHEET, starting_on_a_phone};

const PAGE_FIELD: Point = Point::new(100.0, 32.0);
const OPEN_BUTTON: Point = Point::new(80.0, 80.0);

fn tap(host: &mut ScrollerHost<ControlsApp>, position: Point) {
    for finger in finger_tap(position) {
        host.send_pointer(finger, LATER);
    }
    lay_out(host);
}

fn lay_out(host: &mut ScrollerHost<ControlsApp>) {
    host.frame(LATER);
    host.take_text_input_requests();
}

fn with_the_focus_in_the_sheets_field() -> ScrollerHost<ControlsApp> {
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
    tap(&mut host, POINT_IN_SHEET_FIELD);
    host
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
