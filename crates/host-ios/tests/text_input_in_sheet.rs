use std::time::Duration;

use geometry::{Insets, Point, Size};
use host_apple::{ScrollViewPlace, ScrollerHost, StartingState, ViewSize};
use host_contract::{HostTime, ScrollerMotion, ScrollerName, SheetArea, TextInputRequest};
use host_ios::IOS_ABILITIES;
use host_shared::fallback_preferences;
use host_test_apps::{
    ControlsApp, ControlsPage, POINT_IN_SHEET_CLOSE_BUTTON, POINT_IN_SHEET_FIELD, finger_tap,
};

const AT_START: HostTime = HostTime(Duration::ZERO);
const LATER: HostTime = HostTime(Duration::from_millis(16));

const SHEET: SheetArea = SheetArea {
    size: Size::new(375.0, 234.0),
    covered: Insets::new(0.0, 0.0, 34.0, 0.0),
};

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
        StartingState {
            view: ViewSize {
                width: 375.0,
                height: 812.0,
                scale: 3.0,
                window_buttons: None,
                covered: Insets::default(),
            },
            abilities: IOS_ABILITIES,
            preferences: fallback_preferences(host_contract::Appearance::Light),
            window_focused: false,
        },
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
