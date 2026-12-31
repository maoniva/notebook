use std::time::Duration;

use geometry::Point;
use host_apple::{ScrollerHost, StartingState};
use host_contract::{
    HostEventKind, HostRequest, HostTime, MenuAnchor, Modifiers, PlatformMenu, PlatformMenuEntry,
    PointerButton, PointerEvent, PointerId, PointerKind, PointerPhase, RequestId, ServiceFailure,
    ServiceRequest, ServiceResult,
};
use host_macos::MACOS_ABILITIES;
use host_test_apps::RecordingApp;

use crate::support::{AT_START, WINDOW, preferences};

const AT_100: HostTime = HostTime(Duration::from_millis(100));
const AT_500: HostTime = HostTime(Duration::from_millis(500));

fn menu(label: &str) -> PlatformMenu {
    PlatformMenu {
        label: label.to_owned(),
        entries: vec![PlatformMenuEntry::Separator],
        anchor: MenuAnchor::Point(Point::new(10.0, 10.0)),
    }
}

fn show(id: u64, label: &str) -> HostRequest {
    HostRequest::Service {
        id: RequestId(id),
        service: ServiceRequest::ShowMenu(menu(label)),
    }
}

fn asking(
    requests: impl Fn(&HostEventKind) -> Vec<HostRequest> + 'static,
) -> ScrollerHost<RecordingApp> {
    ScrollerHost::new(
        RecordingApp::responding(requests),
        StartingState {
            view: WINDOW,
            abilities: MACOS_ABILITIES,
            preferences: preferences(),
            gesture_values: host_contract::GestureValues::LEFT_TO_THE_KIT,
            window_focused: false,
        },
        AT_START,
    )
}

const fn mouse(phase: PointerPhase, button: Option<PointerButton>) -> PointerEvent {
    PointerEvent {
        pointer: PointerId(0),
        kind: PointerKind::Mouse,
        phase,
        position: Point::new(30.0, 40.0),
        button,
        modifiers: Modifiers::NONE,
        told_late_by: Duration::ZERO,
    }
}

const PRESS: PointerEvent = mouse(PointerPhase::Down, Some(PointerButton::Primary));
const RELEASE: PointerEvent = mouse(PointerPhase::Up, Some(PointerButton::Primary));

const fn closed(id: u64, chosen: Option<usize>) -> HostEventKind {
    HostEventKind::ServiceReply {
        id: RequestId(id),
        result: ServiceResult::MenuClosed { chosen },
    }
}

#[test]
fn a_menu_waits_for_the_caller_s_own_turn_and_is_answered_when_it_closes() {
    let mut host = asking(|kind| match kind {
        HostEventKind::Pointer(pointer) if pointer.phase == PointerPhase::Down => {
            vec![show(1, "Fruit")]
        }
        _ => Vec::new(),
    });
    host.send_pointer(PRESS, AT_100);
    host.end_layout_pass(AT_100);

    assert!(host.wants_menu_opened());
    assert_eq!(host.app().event_kinds().len(), 2);
    assert_eq!(host.take_menu_to_open(AT_100), Some(menu("Fruit")));
    assert!(!host.wants_menu_opened());
    host.send_pointer(RELEASE, AT_500);
    host.menu_closed(Some(2), AT_500);

    assert_eq!(
        host.app().event_kinds()[2..],
        [
            HostEventKind::Pointer(mouse(PointerPhase::Cancel, None)),
            closed(1, Some(2)),
        ]
    );
}

#[test]
fn a_press_after_a_menu_reaches_the_app_with_its_release() {
    let mut host = asking(|kind| match kind {
        HostEventKind::Started(_) => vec![show(1, "Fruit")],
        _ => Vec::new(),
    });
    host.take_menu_to_open(AT_100);
    host.menu_closed(None, AT_100);

    host.send_pointer(PRESS, AT_500);
    host.send_pointer(RELEASE, AT_500);

    assert_eq!(
        host.app().event_kinds()[1..],
        [
            closed(1, None),
            HostEventKind::Pointer(PRESS),
            HostEventKind::Pointer(RELEASE),
        ]
    );
}

#[test]
fn a_second_menu_waits_until_the_first_closed() {
    let mut host = asking(|kind| match kind {
        HostEventKind::Started(_) => vec![show(1, "Fruit"), show(2, "Low Fruit")],
        _ => Vec::new(),
    });

    assert_eq!(host.take_menu_to_open(AT_100), Some(menu("Fruit")));
    assert_eq!(host.take_menu_to_open(AT_100), None);
    host.menu_closed(None, AT_500);
    assert_eq!(host.take_menu_to_open(AT_500), Some(menu("Low Fruit")));
}

#[test]
fn the_app_closes_a_menu_that_is_open_and_one_that_waits_never_opens() {
    let closes_both = |kind: &HostEventKind| match kind {
        HostEventKind::Started(_) => vec![show(1, "Fruit"), show(2, "Low Fruit")],
        HostEventKind::WindowFocus(false) => vec![
            HostRequest::CloseMenu(RequestId(1)),
            HostRequest::CloseMenu(RequestId(2)),
        ],
        _ => Vec::new(),
    };
    let mut host = asking(closes_both);
    host.take_menu_to_open(AT_100);

    host.set_focus(false, AT_100);

    assert!(host.take_open_menu_to_close());
    assert!(!host.take_open_menu_to_close());
    assert_eq!(host.app().event_kinds()[2..], [closed(2, None)]);
    host.menu_closed(None, AT_500);
    assert_eq!(
        host.app().event_kinds()[2..],
        [closed(2, None), closed(1, None)]
    );
    assert!(!host.wants_menu_opened());
}

#[test]
fn a_menu_the_app_closes_while_the_caller_makes_ready_for_it_is_answered_and_never_opened() {
    let mut host = asking(|kind| match kind {
        HostEventKind::Started(_) => vec![show(1, "Fruit")],
        HostEventKind::WindowFocus(false) => vec![HostRequest::CloseMenu(RequestId(1))],
        _ => Vec::new(),
    });
    assert_eq!(
        host.next_menu_to_open(),
        Some((RequestId(1), MenuAnchor::Point(Point::new(10.0, 10.0))))
    );

    host.set_focus(false, AT_100);

    assert_eq!(host.next_menu_to_open(), None);
    assert_eq!(host.take_menu_to_open(AT_100), None);
    assert_eq!(host.app().event_kinds()[2..], [closed(1, None)]);
}

#[test]
fn no_menu_is_next_while_one_is_open() {
    let mut host = asking(|kind| match kind {
        HostEventKind::Started(_) => vec![show(1, "Fruit"), show(2, "Low Fruit")],
        _ => Vec::new(),
    });
    host.take_menu_to_open(AT_100);

    assert_eq!(host.next_menu_to_open(), None);
}

#[test]
fn a_menu_the_app_closes_as_its_press_ends_is_answered_and_never_opened() {
    let mut host = asking(|kind| match kind {
        HostEventKind::Pointer(pointer) if pointer.phase == PointerPhase::Down => {
            vec![show(1, "Fruit")]
        }
        HostEventKind::Pointer(pointer) if pointer.phase == PointerPhase::Cancel => {
            vec![HostRequest::CloseMenu(RequestId(1))]
        }
        _ => Vec::new(),
    });
    host.send_pointer(PRESS, AT_100);

    assert_eq!(host.take_menu_to_open(AT_100), None);
    assert_eq!(host.app().event_kinds()[3..], [closed(1, None)]);
}

#[test]
fn a_menu_the_caller_did_not_make_ready_for_is_not_given_in_place_of_one_the_app_closed() {
    let mut host = asking(|kind| match kind {
        HostEventKind::Pointer(pointer) if pointer.phase == PointerPhase::Down => {
            vec![show(1, "Fruit"), show(2, "Low Fruit")]
        }
        HostEventKind::Pointer(pointer) if pointer.phase == PointerPhase::Cancel => {
            vec![HostRequest::CloseMenu(RequestId(1))]
        }
        _ => Vec::new(),
    });
    host.send_pointer(PRESS, AT_100);

    assert_eq!(host.take_menu_to_open(AT_100), None);
    assert_eq!(host.app().event_kinds()[3..], [closed(1, None)]);
    assert!(host.take_menus_to_follow().opens_next);
    assert_eq!(host.take_menu_to_open(AT_100), Some(menu("Low Fruit")));
}

#[test]
fn a_menu_is_the_platform_s_from_the_app_s_asking_until_it_closed_or_could_not_be_shown() {
    let mut host = asking(|kind| match kind {
        HostEventKind::Started(_) => vec![show(1, "Fruit")],
        _ => Vec::new(),
    });
    let waiting = host.has_shown_by_platform();
    host.take_menu_to_open(AT_100);
    let open = host.has_shown_by_platform();

    host.menu_not_shown(AT_500);

    assert_eq!(
        (waiting, open, host.has_shown_by_platform()),
        (true, true, false)
    );
    assert_eq!(
        host.app().event_kinds()[1..],
        [HostEventKind::ServiceReply {
            id: RequestId(1),
            result: ServiceResult::Failed(ServiceFailure::Unavailable),
        }]
    );
}
