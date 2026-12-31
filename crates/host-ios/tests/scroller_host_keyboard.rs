use std::time::Duration;

use geometry::{Insets, Point, Rect, Size};
use host_apple::{ScrollerHost, StartingState, ViewSize};
use host_contract::{Appearance, HostEventKind, HostTime, Preferences};
use host_ios::IOS_ABILITIES;

use host_test_apps::RecordingApp;

const AT_START: HostTime = HostTime(Duration::ZERO);
const LATER: HostTime = HostTime(Duration::from_millis(16));

const PHONE: ViewSize = ViewSize {
    width: 402.0,
    height: 874.0,
    scale: 3.0,
    window_buttons: None,
    covered: Insets {
        top: 62.0,
        right: 0.0,
        bottom: 34.0,
        left: 0.0,
    },
};

fn hosting() -> ScrollerHost<RecordingApp> {
    ScrollerHost::new(
        RecordingApp::responding(|_| Vec::new()),
        StartingState {
            view: PHONE,
            abilities: IOS_ABILITIES,
            preferences: Preferences {
                appearance: Appearance::Light,
                double_click_interval: Duration::from_millis(500),
                caret_blink_interval: Some(Duration::from_millis(500)),
                reduce_motion: false,
                body_text_size: 17,
                time_zone: host_contract::TimeZoneOffsets::utc(),
                replaces_misspelled_words: false,
                capitalizes_sentences: false,
            },
            gesture_values: host_ios::IOS_GESTURE_VALUES,
            window_focused: false,
        },
        AT_START,
    )
}

const fn keyboard_from(top: f32) -> Rect {
    Rect::new(Point::new(0.0, top), Size::new(402.0, 874.0 - top))
}

#[test]
fn the_keyboard_s_rectangle_is_sent_once_for_each_place_it_moves_to() {
    let mut host = hosting();

    host.set_keyboard(Some(keyboard_from(800.0)), LATER);
    host.set_keyboard(Some(keyboard_from(600.0)), LATER);
    host.set_keyboard(Some(keyboard_from(600.0)), LATER);
    host.set_keyboard(None, LATER);

    let keyboards: Vec<_> = host.app().event_kinds()[1..]
        .iter()
        .map(|kind| match kind {
            HostEventKind::StateChanged(state) => state.area.keyboard,
            other => panic!("expected a new state, got {other:?}"),
        })
        .collect();
    assert_eq!(
        keyboards,
        [Some(keyboard_from(800.0)), Some(keyboard_from(600.0)), None]
    );
}

#[test]
fn the_keyboard_s_rectangle_stays_when_the_view_changes_size() {
    let mut host = hosting();
    host.set_keyboard(Some(keyboard_from(560.0)), LATER);

    host.resize(
        ViewSize {
            scale: 2.0,
            ..PHONE
        },
        LATER,
    );

    assert_eq!(host.state().area.keyboard, Some(keyboard_from(560.0)));
}
