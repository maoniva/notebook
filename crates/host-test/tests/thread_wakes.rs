use std::thread;

use geometry::Size;
use host_contract::{HostEventKind, Lifecycle};
use host_test::{TestHost, linux_desktop_state};

use crate::recording_app::RecordingApp;

const WINDOW: Size = Size::new(800.0, 600.0);

fn woken_count(host: &TestHost<RecordingApp>) -> usize {
    host.app()
        .event_kinds()
        .iter()
        .filter(|kind| **kind == HostEventKind::WokenByThread)
        .count()
}

#[test]
fn the_app_gets_its_waker_before_it_is_started() {
    let host = TestHost::new(RecordingApp::new(), linux_desktop_state(WINDOW));

    assert!(host.app().thread_waker.is_some());
    assert_eq!(woken_count(&host), 0);
}

#[test]
fn wakes_from_another_thread_are_delivered_as_one_event_when_the_test_passes_them() {
    let mut host = TestHost::new(RecordingApp::new(), linux_desktop_state(WINDOW));
    let waker = host.app().thread_waker.clone().unwrap();

    thread::spawn(move || {
        waker.wake();
        waker.wake();
    })
    .join()
    .unwrap();
    assert_eq!(woken_count(&host), 0);
    host.pass_thread_wakes();
    host.pass_thread_wakes();

    assert_eq!(woken_count(&host), 1);
}

#[test]
fn a_wake_made_inside_a_call_is_delivered_right_after_that_call() {
    let mut app = RecordingApp::new();
    app.wakes_in_event = Some(|kind| *kind == HostEventKind::Lifecycle(Lifecycle::Foreground));
    let mut host = TestHost::new(app, linux_desktop_state(WINDOW));

    host.send_lifecycle(Lifecycle::Foreground);

    assert_eq!(
        host.app().event_kinds()[1..],
        [
            HostEventKind::Lifecycle(Lifecycle::Foreground),
            HostEventKind::WokenByThread
        ]
    );
}
