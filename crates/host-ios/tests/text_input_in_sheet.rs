use std::time::Duration;

use geometry::{Insets, Point, Size};
use host_apple::{ScrollerHost, StartingState, ViewSize};
use host_contract::{
    HostTime, Modifiers, PointerButton, PointerEvent, PointerId, PointerKind, PointerPhase,
    SheetArea,
};
use host_ios::IOS_ABILITIES;
use host_shared::fallback_preferences;
use host_test_apps::{ControlsApp, ControlsPage};

const AT_START: HostTime = HostTime(Duration::ZERO);
const LATER: HostTime = HostTime(Duration::from_millis(16));

const SHEET: SheetArea = SheetArea {
    size: Size::new(375.0, 234.0),
    covered: Insets::new(0.0, 0.0, 34.0, 0.0),
};

const PAGE_FIELD: Point = Point::new(100.0, 32.0);
const OPEN_BUTTON: Point = Point::new(80.0, 80.0);
const SHEET_FIELD: Point = Point::new(100.0, 8192.0 + 168.0);
const SHEET_CLOSE_BUTTON: Point = Point::new(190.0, 8192.0 + 44.0);

fn tap(host: &mut ScrollerHost<ControlsApp>, position: Point) {
    for phase in [PointerPhase::Down, PointerPhase::Up] {
        let finger = PointerEvent {
            pointer: PointerId(1),
            kind: PointerKind::Finger,
            phase,
            position,
            button: Some(PointerButton::Primary),
            modifiers: Modifiers::NONE,
            told_late_by: Duration::ZERO,
        };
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
    tap(&mut host, SHEET_FIELD);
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

    tap(&mut host, SHEET_CLOSE_BUTTON);

    assert!(!host.text_input_lies_in_sheet());
}

#[test]
fn the_text_input_lies_in_the_app_area_again_once_the_person_dismissed_the_sheet() {
    let mut host = with_the_focus_in_the_sheets_field();

    host.dismiss_sheet(LATER);
    lay_out(&mut host);

    assert!(!host.text_input_lies_in_sheet());
}
