use std::time::Duration;

use geometry::{Insets, Point, Rect, Scale, Size};
use host_contract::{
    Appearance, EventOutcome, HitKind, HostEvent, HostEventKind, HostState, HostTime, Key,
    KeyConventions, KeyEvent, KeyState, Lifecycle, Modifiers, PointerKind, ScrollDelta,
    ScrollEvent, ScrollPhase, ScrollerMotion, Scrolling,
};
use host_test::{TestHost, linux_desktop_state};

use crate::recording_app::RecordingApp;

const WINDOW: Size = Size::new(800.0, 600.0);

const fn ios_like_state() -> HostState {
    let mut state = linux_desktop_state(Size::new(390.0, 844.0));
    state.area.scale = Scale(3.0);
    state.area.covered = Insets::new(47.0, 0.0, 34.0, 0.0);
    state.area.keyboard = Some(Rect::new(Point::new(0.0, 508.0), Size::new(390.0, 336.0)));
    state.abilities.primary_pointer = PointerKind::Finger;
    state.abilities.draws_caret = true;
    state.abilities.draws_selection = true;
    state.abilities.handles_selection_gestures = true;
    state.abilities.scrolling = Scrolling::HostScroller;
    state.abilities.key_conventions = KeyConventions::CommandKey;
    state.preferences.appearance = Appearance::Dark;
    state.preferences.caret_blink_interval = None;
    state
}

fn key(character: &str, state: KeyState) -> KeyEvent {
    KeyEvent {
        key: Key::Character(character.to_owned()),
        state,
        repeat: false,
        modifiers: Modifiers::NONE,
        text: None,
    }
}

#[test]
fn the_first_event_is_started_at_time_zero_with_the_state_the_test_gave() {
    let host = TestHost::new(RecordingApp::new(), linux_desktop_state(WINDOW));

    assert_eq!(
        host.app().events,
        [HostEvent {
            time: HostTime(Duration::ZERO),
            kind: HostEventKind::Started(linux_desktop_state(WINDOW)),
        }]
    );
}

#[test]
fn the_host_reports_whatever_mix_of_abilities_the_test_asks_for() {
    let mut mixed = linux_desktop_state(WINDOW);
    mixed.abilities.primary_pointer = PointerKind::Pen;
    mixed.abilities.draws_caret = true;
    mixed.abilities.scrolling = Scrolling::HostScroller;
    let mut host = TestHost::new(RecordingApp::new(), mixed);

    host.set_state(ios_like_state());

    assert_eq!(
        host.app().event_kinds(),
        [
            HostEventKind::Started(mixed),
            HostEventKind::StateChanged(ios_like_state()),
        ]
    );
    assert_eq!(host.state(), ios_like_state());
}

#[test]
fn a_release_whose_press_was_never_sent_is_dropped() {
    let mut host = TestHost::new(RecordingApp::new(), linux_desktop_state(WINDOW));

    let dropped = host.send_key(key("a", KeyState::Released));
    host.send_key(key("b", KeyState::Pressed));
    let delivered = host.send_key(key("b", KeyState::Released));

    assert_eq!((dropped, delivered), (None, Some(EventOutcome::Ignored)));
    assert_eq!(
        host.app().event_kinds()[1..],
        [
            HostEventKind::Key(key("b", KeyState::Pressed)),
            HostEventKind::Key(key("b", KeyState::Released)),
        ]
    );
}

#[test]
fn lifecycle_focus_and_hit_kind_pass_through() {
    let mut host = TestHost::new(RecordingApp::new(), linux_desktop_state(WINDOW));

    host.send_lifecycle(Lifecycle::Background);
    host.set_window_focus(false);

    assert_eq!(
        host.app().event_kinds()[1..],
        [
            HostEventKind::Lifecycle(Lifecycle::Background),
            HostEventKind::WindowFocus(false),
        ]
    );
    assert_eq!(host.hit_kind(Point::new(5.0, 5.0)), HitKind::Control);
}

#[test]
fn a_host_that_owns_its_scroller_reports_its_moves() {
    let mut host = TestHost::new(RecordingApp::new(), ios_like_state());

    host.move_scroller(-12.5, ScrollerMotion::Dragging);

    assert_eq!(
        host.app().event_kinds()[1..],
        [HostEventKind::ScrollerMoved {
            scroller_offset: -12.5,
            motion: ScrollerMotion::Dragging,
        }]
    );
}

#[test]
#[should_panic(expected = "a host that owns its scroller sends no scrolling input")]
fn a_host_that_owns_its_scroller_refuses_scrolling_input() {
    let mut host = TestHost::new(RecordingApp::new(), ios_like_state());

    host.send_scroll(ScrollEvent {
        delta: ScrollDelta::Lines(geometry::Vector::new(0.0, 3.0)),
        phase: ScrollPhase::Wheel,
        position: Point::new(10.0, 10.0),
        modifiers: Modifiers::NONE,
    });
}
