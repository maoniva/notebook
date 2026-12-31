use std::time::Duration;

use geometry::{Insets, Point, Rect, Size};
use host_apple::{ScrollerHost, StartingState, ViewSize};
use host_contract::{App, HostTime, Key, KeyEvent, KeyState, Modifiers, NamedKey, SheetArea};
use host_ios::IOS_ABILITIES;
use host_shared::fallback_preferences;
use host_test_apps::{ControlsApp, ControlsPage, POINT_IN_SHEET_FIELD, finger_tap};

pub const AT_START: HostTime = HostTime(Duration::ZERO);
pub const LATER: HostTime = HostTime(Duration::from_millis(16));

pub const SHEET: SheetArea = SheetArea {
    size: Size::new(375.0, 234.0),
    covered: Insets::new(0.0, 0.0, 34.0, 0.0),
};

const PAGE_FIELD: Point = Point::new(100.0, 32.0);
const OPEN_BUTTON: Point = Point::new(80.0, 80.0);

pub const fn press_of(key: NamedKey) -> KeyEvent {
    KeyEvent {
        key: Key::Named(key),
        state: KeyState::Pressed,
        repeat: false,
        modifiers: Modifiers::NONE,
        text: None,
    }
}

pub const fn region_in_sheet(top: f32, height: f32) -> Rect {
    Rect::new(
        SheetArea::in_app_area_coordinates(Point::new(0.0, top)),
        Size::new(375.0, height),
    )
}

pub fn starting_on_a_phone() -> StartingState {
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
        gesture_values: host_ios::IOS_GESTURE_VALUES,
        window_focused: false,
    }
}

pub fn tap(host: &mut ScrollerHost<ControlsApp>, position: Point) {
    for finger in finger_tap(position) {
        host.send_pointer(finger, LATER);
    }
    lay_out(host);
}

pub fn lay_out(host: &mut ScrollerHost<ControlsApp>) {
    host.frame(LATER);
    host.take_text_input_requests();
    host.tell_of_keyboard_where_text_input_started(LATER);
}

pub fn set_sheet<A: App>(host: &mut ScrollerHost<A>, sheet: SheetArea, now: HostTime) {
    host.set_sheet_under_keyboard(sheet, 0.0, now);
}

pub fn opening_the_sheet_from_the_pages_field() -> ScrollerHost<ControlsApp> {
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
    set_sheet(&mut host, SHEET, LATER);
    lay_out(&mut host);
    host
}

pub fn with_the_focus_in_the_sheets_field() -> ScrollerHost<ControlsApp> {
    let mut host = opening_the_sheet_from_the_pages_field();
    tap(&mut host, POINT_IN_SHEET_FIELD);
    host
}
