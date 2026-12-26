use std::time::Duration;

use geometry::{Insets, Point, Rect, Scale, Size};
use host_contract::{
    Appearance, EventOutcome, HitKind, HostEvent, HostEventKind, HostRequest, HostState, HostTime,
    Key, KeyConventions, KeyEvent, KeyState, Lifecycle, Modifiers, PointerKind, ScrollAxis,
    ScrollBar, ScrollDelta, ScrollEvent, ScrollPhase, Scroller, ScrollerMotion, ScrollerMove,
    ScrollerName, Scrolling,
};
use host_test::{TestHost, linux_desktop_state};

use crate::recording_app::RecordingApp;

const WINDOW: Size = Size::new(800.0, 600.0);

fn ios_like_state() -> HostState {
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
    let mut host = TestHost::new(RecordingApp::new(), mixed.clone());

    host.set_state(ios_like_state());

    assert_eq!(
        host.app().event_kinds(),
        [
            HostEventKind::Started(mixed),
            HostEventKind::StateChanged(ios_like_state()),
        ]
    );
    assert_eq!(*host.state(), ios_like_state());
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

const NOTEBOOK: ScrollerName = ScrollerName("notebook");
const ROW: ScrollerName = ScrollerName("toolbar row");

const fn scroller(name: ScrollerName, region: Rect) -> Scroller {
    Scroller {
        name,
        axis: ScrollAxis::Vertical,
        region,
        extent: 2000.0,
        scroller_offset: 0.0,
        scroll_bar: ScrollBar::Shown,
        moved: ScrollerMove::Jump,
    }
}

const AREA: Rect = Rect::new(Point::new(0.0, 0.0), Size::new(390.0, 844.0));
const BAR: Rect = Rect::new(Point::new(16.0, 278.0), Size::new(358.0, 50.0));

fn app_setting(scrollers: Vec<Scroller>) -> RecordingApp {
    RecordingApp::responding(move |kind| match kind {
        HostEventKind::Started(_) => scrollers
            .iter()
            .map(|scroller| HostRequest::SetScroller(*scroller))
            .collect(),
        HostEventKind::Lifecycle(Lifecycle::Background) => {
            vec![HostRequest::RemoveScroller(ROW)]
        }
        _ => Vec::new(),
    })
}

#[test]
fn a_host_that_owns_its_scrollers_reports_the_moves_of_each_by_its_name() {
    let mut host = TestHost::new(
        app_setting(vec![scroller(NOTEBOOK, AREA), scroller(ROW, BAR)]),
        ios_like_state(),
    );

    host.move_scroller(NOTEBOOK, -12.5, ScrollerMotion::Dragging);
    host.move_scroller(ROW, 40.0, ScrollerMotion::Decelerating);

    assert_eq!(
        host.app().event_kinds()[1..],
        [
            HostEventKind::ScrollerMoved {
                scroller: NOTEBOOK,
                scroller_offset: -12.5,
                motion: ScrollerMotion::Dragging,
            },
            HostEventKind::ScrollerMoved {
                scroller: ROW,
                scroller_offset: 40.0,
                motion: ScrollerMotion::Decelerating,
            },
        ]
    );
    assert_eq!(
        host.scroller(ROW).map(|row| row.scroller_offset),
        Some(40.0)
    );
    assert_eq!(host.parent_of(ROW), Some(NOTEBOOK));
    assert_eq!(host.parent_of(NOTEBOOK), None);
}

#[test]
fn a_removed_scroller_no_longer_lives() {
    let mut host = TestHost::new(
        app_setting(vec![scroller(NOTEBOOK, AREA), scroller(ROW, BAR)]),
        ios_like_state(),
    );

    host.send_lifecycle(Lifecycle::Background);

    assert_eq!(host.scroller(ROW), None);
    assert_eq!(host.scrollers(), [scroller(NOTEBOOK, AREA)]);
}

#[test]
#[should_panic(expected = "no scroller named \"toolbar row\" lives to move")]
fn a_move_of_a_scroller_that_does_not_live_is_a_broken_promise() {
    let mut host = TestHost::new(
        app_setting(vec![scroller(NOTEBOOK, AREA)]),
        ios_like_state(),
    );

    host.move_scroller(ROW, 40.0, ScrollerMotion::Dragging);
}

#[test]
#[should_panic(expected = "which it does not nest in")]
fn two_scrollers_that_overlap_without_nesting_are_a_broken_promise() {
    let half_way_out = Rect::new(Point::new(300.0, 278.0), Size::new(358.0, 50.0));
    TestHost::new(
        app_setting(vec![scroller(NOTEBOOK, AREA), scroller(ROW, half_way_out)]),
        ios_like_state(),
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

#[test]
fn a_memory_warning_reaches_the_app_at_the_host_s_time() {
    let mut host = TestHost::new(RecordingApp::new(), linux_desktop_state(WINDOW));
    host.advance_time(Duration::from_millis(40));

    host.send_memory_warning();

    assert_eq!(
        host.app().events.last(),
        Some(&HostEvent {
            time: HostTime(Duration::from_millis(40)),
            kind: HostEventKind::MemoryWarning,
        })
    );
}
