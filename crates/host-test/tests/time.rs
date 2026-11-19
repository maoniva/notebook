use std::time::Duration;

use geometry::Size;
use host_contract::{HostEventKind, HostRequest, HostTime};
use host_test::{TestHost, linux_desktop_state};

use crate::recording_app::RecordingApp;

const WINDOW: Size = Size::new(800.0, 600.0);

const fn millis(milliseconds: u64) -> Duration {
    Duration::from_millis(milliseconds)
}

fn wake_times(app: &RecordingApp) -> Vec<Duration> {
    app.events
        .iter()
        .filter(|event| event.kind == HostEventKind::Wake)
        .map(|event| event.time.0)
        .collect()
}

fn blinking_app() -> RecordingApp {
    let mut next_wake = Duration::ZERO;
    RecordingApp::responding(move |kind| match kind {
        HostEventKind::Started(_) | HostEventKind::Wake => {
            next_wake += millis(500);
            vec![HostRequest::WakeAt(HostTime(next_wake)), HostRequest::Frame]
        }
        _ => Vec::new(),
    })
}

#[test]
fn a_wake_comes_only_when_the_test_moves_the_clock_to_it() {
    let mut host = TestHost::new(blinking_app(), linux_desktop_state(WINDOW));

    host.advance_time(millis(499));
    let before = wake_times(host.app());
    host.advance_time(millis(1));

    assert_eq!(before, []);
    assert_eq!(wake_times(host.app()), [millis(500)]);
    assert_eq!(host.time(), HostTime(millis(500)));
}

#[test]
fn moving_the_clock_far_delivers_every_wake_on_the_way_at_its_own_time() {
    let mut host = TestHost::new(blinking_app(), linux_desktop_state(WINDOW));

    host.advance_time(millis(1700));

    assert_eq!(
        wake_times(host.app()),
        [millis(500), millis(1000), millis(1500)]
    );
    assert_eq!(host.time(), HostTime(millis(1700)));
}

#[test]
fn a_later_wake_request_replaces_the_one_before() {
    let mut host = TestHost::new(
        RecordingApp::responding(|kind| match kind {
            HostEventKind::Started(_) => vec![
                HostRequest::WakeAt(HostTime(millis(100))),
                HostRequest::WakeAt(HostTime(millis(300))),
            ],
            _ => Vec::new(),
        }),
        linux_desktop_state(WINDOW),
    );

    host.advance_time(millis(1000));

    assert_eq!(wake_times(host.app()), [millis(300)]);
}

#[test]
fn frames_are_drawn_at_the_time_on_the_tests_clock() {
    let mut host = TestHost::new(blinking_app(), linux_desktop_state(WINDOW));

    host.refresh();
    host.advance_time(millis(500));
    host.refresh();
    host.advance_time(millis(16));
    host.refresh();

    assert_eq!(host.app().frame_request_times, [millis(0), millis(500)]);
}

#[test]
fn an_animation_that_asks_for_a_frame_from_each_frame_gets_one_at_each_refresh() {
    let mut app = RecordingApp::responding(|kind| match kind {
        HostEventKind::Started(_) => vec![HostRequest::Frame],
        _ => Vec::new(),
    });
    app.requests_from_draw_frame = vec![HostRequest::Frame];
    let mut host = TestHost::new(app, linux_desktop_state(WINDOW));

    for _ in 0..3 {
        host.refresh();
        host.advance_time(millis(16));
    }

    assert_eq!(
        host.app().frame_request_times,
        [millis(0), millis(16), millis(32)]
    );
}

#[test]
#[should_panic(expected = "more than 100 times")]
fn an_app_that_asks_to_be_woken_now_forever_fails() {
    let mut host = TestHost::new(
        RecordingApp::responding(|kind| match kind {
            HostEventKind::Started(_) | HostEventKind::Wake => {
                vec![HostRequest::WakeAt(HostTime(Duration::ZERO))]
            }
            _ => Vec::new(),
        }),
        linux_desktop_state(WINDOW),
    );

    host.advance_time(millis(1));
}
