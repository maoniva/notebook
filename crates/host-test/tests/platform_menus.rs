use std::time::Duration;

use geometry::{Point, Size};
use host_contract::{
    EventOutcome, HostEventKind, HostRequest, HostState, Key, KeyEvent, KeyState, MenuAnchor,
    Menus, Modifiers, NamedKey, PlatformMenu, PlatformMenuButton, PlatformMenuEntry,
    PlatformMenuItem, PointerButton, PointerEvent, PointerId, PointerKind, PointerPhase, RequestId,
    ServiceRequest, ServiceResult,
};
use host_test::{TestHost, macos_desktop_state};

use crate::recording_app::RecordingApp;

fn showing_platform_menus() -> HostState {
    let mut state = macos_desktop_state(Size::new(400.0, 300.0));
    state.abilities.menus = Menus::Platform;
    state
}

fn item(label: &str, enabled: bool) -> PlatformMenuEntry {
    PlatformMenuEntry::Item(PlatformMenuItem {
        label: label.to_owned(),
        second_line: None,
        picture: None,
        checked: false,
        enabled,
        destructive: false,
    })
}

fn show_menu(id: u64) -> HostRequest {
    HostRequest::Service {
        id: RequestId(id),
        service: ServiceRequest::ShowMenu(PlatformMenu {
            label: "Fruit".to_owned(),
            entries: vec![item("Apples", true), item("Bananas", false)],
            anchor: MenuAnchor::Point(Point::new(10.0, 10.0)),
        }),
    }
}

const fn mouse(phase: PointerPhase) -> PointerEvent {
    PointerEvent {
        pointer: PointerId(0),
        kind: PointerKind::Mouse,
        phase,
        position: Point::new(30.0, 40.0),
        button: Some(PointerButton::Primary),
        modifiers: Modifiers::NONE,
        told_late_by: Duration::ZERO,
    }
}

fn opening_a_menu_at_a_press() -> TestHost<RecordingApp> {
    let app = RecordingApp::responding(|kind| match kind {
        HostEventKind::Pointer(pointer) if pointer.phase == PointerPhase::Down => {
            vec![show_menu(1)]
        }
        HostEventKind::Wake => vec![HostRequest::CloseMenu(RequestId(1))],
        HostEventKind::WindowFocus(true) => vec![HostRequest::WakeAt(host_contract::HostTime(
            Duration::from_millis(50),
        ))],
        _ => Vec::new(),
    });
    TestHost::new(app, showing_platform_menus())
}

fn heard_since(host: &TestHost<RecordingApp>, first: usize) -> Vec<HostEventKind> {
    let events = &host.app().events[first..];
    events.iter().map(|event| event.kind.clone()).collect()
}

const fn closed(chosen: Option<usize>) -> HostEventKind {
    HostEventKind::ServiceReply {
        id: RequestId(1),
        result: ServiceResult::MenuClosed { chosen },
    }
}

#[test]
fn a_press_that_opens_a_menu_is_cancelled_and_its_release_never_reaches_the_app() {
    let mut host = opening_a_menu_at_a_press();
    host.send_pointer(mouse(PointerPhase::Down));

    let release = host.send_pointer(mouse(PointerPhase::Up));

    assert_eq!(release, EventOutcome::Handled);
    assert_eq!(
        heard_since(&host, 2),
        [HostEventKind::Pointer(PointerEvent {
            button: None,
            ..mouse(PointerPhase::Cancel)
        })]
    );
    assert_eq!(
        host.platform_menu().map(|menu| menu.label.as_str()),
        Some("Fruit")
    );
    host.choose_platform_menu_item(0);
    assert_eq!(heard_since(&host, 3), [closed(Some(0))]);
    assert_eq!(host.platform_menu(), None);
}

#[test]
fn a_press_outside_or_escape_closes_an_open_menu_and_reaches_nothing_else() {
    let escape = KeyEvent {
        key: Key::Named(NamedKey::Escape),
        state: KeyState::Pressed,
        repeat: false,
        modifiers: Modifiers::NONE,
        text: None,
    };
    let mut pressed = opening_a_menu_at_a_press();
    let mut by_key = opening_a_menu_at_a_press();
    for host in [&mut pressed, &mut by_key] {
        host.send_pointer(mouse(PointerPhase::Down));
        host.send_pointer(mouse(PointerPhase::Up));
    }

    pressed.send_pointer(mouse(PointerPhase::Down));
    pressed.send_pointer(mouse(PointerPhase::Up));
    by_key.send_key(escape);

    assert_eq!(heard_since(&pressed, 3), [closed(None)]);
    assert_eq!(heard_since(&by_key, 3), [closed(None)]);
}

#[test]
fn a_wake_reaches_the_app_while_a_menu_is_open_and_the_app_can_close_it_then() {
    let mut host = opening_a_menu_at_a_press();
    host.set_window_focus(true);
    host.send_pointer(mouse(PointerPhase::Down));

    host.advance_time(Duration::from_millis(60));

    assert_eq!(heard_since(&host, 4), [HostEventKind::Wake, closed(None)]);
    assert_eq!(host.platform_menu(), None);
}

#[test]
#[should_panic(expected = "can be chosen")]
fn a_greyed_item_cannot_be_chosen() {
    let mut host = opening_a_menu_at_a_press();
    host.send_pointer(mouse(PointerPhase::Down));

    host.choose_platform_menu_item(1);
}

#[test]
#[should_panic(expected = "asked a host that shows no menus for one")]
fn a_menu_asked_of_a_host_that_shows_none_is_a_broken_promise() {
    let app = RecordingApp::responding(|_| vec![show_menu(1)]);

    TestHost::new(app, macos_desktop_state(Size::new(400.0, 300.0)));
}

#[test]
#[should_panic(expected = "asked a host that shows no rows of buttons for one")]
fn a_row_of_buttons_asked_of_a_host_that_shows_none_is_a_broken_promise() {
    let app = RecordingApp::responding(|_| {
        vec![HostRequest::Service {
            id: RequestId(1),
            service: ServiceRequest::ShowMenu(PlatformMenu {
                label: "Fruit".to_owned(),
                entries: vec![PlatformMenuEntry::ButtonRow(vec![PlatformMenuButton {
                    item: PlatformMenuItem {
                        label: "Pick Fruit…".to_owned(),
                        second_line: None,
                        picture: None,
                        checked: false,
                        enabled: true,
                        destructive: false,
                    },
                    short_label: "Pick".to_owned(),
                }])],
                anchor: MenuAnchor::Point(Point::new(10.0, 10.0)),
            }),
        }]
    });

    TestHost::new(app, showing_platform_menus());
}
