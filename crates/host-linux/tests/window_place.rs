use std::time::Duration;

use geometry::Size;
use host_contract::{HostEventKind, HostTime, ScreenPosition, WindowPlace};
use host_linux::{SurfaceSize, WindowHost, WindowReport};

use host_test_apps::RecordingApp;

const AT_START: HostTime = HostTime(Duration::ZERO);
const LATER: HostTime = HostTime(Duration::from_millis(16));

fn host_with_surface(width: u32, height: u32, scale_factor: f64) -> WindowHost<RecordingApp> {
    WindowHost::new(
        RecordingApp::responding(|_| Vec::new()),
        SurfaceSize {
            width,
            height,
            scale_factor,
        },
        AT_START,
    )
}

fn places_sent(host: &WindowHost<RecordingApp>) -> Vec<WindowPlace> {
    host.app()
        .event_kinds()
        .into_iter()
        .filter_map(|kind| match kind {
            HostEventKind::WindowPlaced(place) => Some(place),
            _ => None,
        })
        .collect()
}

const fn at(x: i32, y: i32) -> ScreenPosition {
    ScreenPosition { x, y }
}

#[test]
fn the_window_s_place_is_reported_in_the_app_s_pixels() {
    let mut host = host_with_surface(2400, 1800, 2.0);

    host.report_window(
        WindowReport {
            position: Some(at(100, -50)),
            maximised: false,
            full_screen: false,
        },
        AT_START,
    );

    assert_eq!(
        places_sent(&host),
        [WindowPlace {
            size: Size::new(1200.0, 900.0),
            position: Some(at(100, -50)),
            maximised: false,
        }]
    );
}

#[test]
fn a_report_that_changes_nothing_sends_nothing() {
    let mut host = host_with_surface(800, 600, 1.0);
    let report = WindowReport {
        position: Some(at(10, 20)),
        maximised: false,
        full_screen: false,
    };

    host.report_window(report, AT_START);
    host.report_window(report, LATER);

    assert_eq!(places_sent(&host).len(), 1);
}

#[test]
fn a_report_after_a_resize_gives_the_new_size_after_the_new_state() {
    let mut host = host_with_surface(800, 600, 1.0);
    host.report_window(
        WindowReport {
            position: Some(at(10, 20)),
            maximised: false,
            full_screen: false,
        },
        AT_START,
    );

    host.resize(
        SurfaceSize {
            width: 900,
            height: 700,
            scale_factor: 1.0,
        },
        LATER,
    );
    host.report_window(
        WindowReport {
            position: Some(at(10, 20)),
            maximised: false,
            full_screen: false,
        },
        LATER,
    );

    let kinds = host.app().event_kinds();
    assert!(matches!(
        kinds[kinds.len() - 2],
        HostEventKind::StateChanged(_)
    ));
    assert_eq!(
        kinds[kinds.len() - 1],
        HostEventKind::WindowPlaced(WindowPlace {
            size: Size::new(900.0, 700.0),
            position: Some(at(10, 20)),
            maximised: false,
        })
    );
}

#[test]
fn a_maximised_window_reports_the_size_and_position_it_returns_to() {
    let mut host = host_with_surface(800, 600, 1.0);
    host.report_window(
        WindowReport {
            position: Some(at(10, 20)),
            maximised: false,
            full_screen: false,
        },
        AT_START,
    );

    host.resize(
        SurfaceSize {
            width: 1920,
            height: 1080,
            scale_factor: 1.0,
        },
        LATER,
    );
    host.report_window(
        WindowReport {
            position: Some(at(0, 0)),
            maximised: true,
            full_screen: false,
        },
        LATER,
    );

    assert_eq!(
        places_sent(&host).last(),
        Some(&WindowPlace {
            size: Size::new(800.0, 600.0),
            position: Some(at(10, 20)),
            maximised: true,
        })
    );
}

#[test]
fn a_window_opened_maximised_returns_to_the_place_it_was_opened_at() {
    let mut host = host_with_surface(1920, 1080, 1.0);

    host.opened_at(WindowPlace {
        size: Size::new(900.0, 700.0),
        position: Some(at(30, 40)),
        maximised: true,
    });
    host.report_window(
        WindowReport {
            position: Some(at(0, 0)),
            maximised: true,
            full_screen: false,
        },
        AT_START,
    );

    assert_eq!(
        places_sent(&host),
        [WindowPlace {
            size: Size::new(900.0, 700.0),
            position: Some(at(30, 40)),
            maximised: true,
        }]
    );
}

#[test]
fn a_window_whose_position_the_platform_keeps_to_itself_reports_none() {
    let mut host = host_with_surface(800, 600, 1.0);

    host.report_window(
        WindowReport {
            position: None,
            maximised: false,
            full_screen: false,
        },
        AT_START,
    );

    assert_eq!(
        places_sent(&host),
        [WindowPlace {
            size: Size::new(800.0, 600.0),
            position: None,
            maximised: false,
        }]
    );
}
