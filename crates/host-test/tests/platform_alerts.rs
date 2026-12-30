use std::time::Duration;

use geometry::{Point, Size};
use host_contract::{
    AlertAnswer, AlertButton, AlertButtonKind, AlertField, AlertFieldCheck, Alerts, Capitalize,
    EventOutcome, HostEventKind, HostRequest, HostState, HostTime, InputContentType, Key, KeyEvent,
    KeyState, MenuAnchor, Menus, ModifierKey, Modifiers, NamedKey, PlatformAlert, PlatformMenu,
    PointerButton, PointerEvent, PointerId, PointerKind, PointerPhase, RequestId, ReturnKey,
    ServiceRequest, ServiceResult, TextInputRequest,
};
use host_test::{TestHost, macos_desktop_state};

use crate::recording_app::RecordingApp;

type Host = TestHost<RecordingApp>;

fn showing_platform_alerts() -> HostState {
    let mut state = macos_desktop_state(Size::new(400.0, 300.0));
    state.abilities.alerts = Alerts::Platform;
    state
}

fn refused() -> AlertFieldCheck {
    AlertFieldCheck::Refused {
        problem: Some("A fruit needs a name.".to_owned()),
    }
}

fn show_alert(confirm: AlertButtonKind, field: Option<AlertField>) -> HostRequest {
    let button = |label: &str, kind| AlertButton {
        label: label.to_owned(),
        kind,
    };
    HostRequest::Service {
        id: RequestId(1),
        service: ServiceRequest::ShowAlert(Box::new(PlatformAlert {
            title: "Fruit".to_owned(),
            message: None,
            field,
            buttons: vec![
                button("Cancel", AlertButtonKind::Cancel),
                button("Go On", confirm),
            ],
        })),
    }
}

fn ask_for_a_name() -> HostRequest {
    show_alert(
        AlertButtonKind::Default,
        Some(AlertField {
            text: "Apples".to_owned(),
            placeholder: "Name".to_owned(),
            label: "Name".to_owned(),
            check: AlertFieldCheck::Accepted,
        }),
    )
}

fn answers_to(kind: &HostEventKind, asked: HostRequest) -> Vec<HostRequest> {
    match kind {
        HostEventKind::Pointer(pointer) if pointer.phase == PointerPhase::Down => vec![asked],
        HostEventKind::AlertTextChanged { alert, text } => {
            let check = if text.is_empty() {
                refused()
            } else {
                AlertFieldCheck::Accepted
            };
            vec![HostRequest::AlertFieldChecked(*alert, check)]
        }
        HostEventKind::Wake => vec![HostRequest::CloseAlert(RequestId(1))],
        HostEventKind::WindowFocus(true) => {
            vec![HostRequest::WakeAt(HostTime(Duration::from_millis(50)))]
        }
        _ => Vec::new(),
    }
}

fn asked_for_a_name() -> Host {
    opened_by_a_press(RecordingApp::responding(|kind| {
        answers_to(kind, ask_for_a_name())
    }))
}

fn asked_before_a_deletion() -> Host {
    opened_by_a_press(RecordingApp::responding(|kind| {
        answers_to(kind, show_alert(AlertButtonKind::Destructive, None))
    }))
}

fn opened_by_a_press(app: RecordingApp) -> Host {
    let mut host = TestHost::new(app, showing_platform_alerts());
    host.set_window_focus(true);
    host.send_pointer(mouse(PointerPhase::Down));
    host
}

const EVENTS_UNTIL_ASKED: usize = 3;
const EVENTS_UNTIL_OPEN: usize = EVENTS_UNTIL_ASKED + 1;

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

fn press(host: &mut Host, key: &Key, text: Option<&str>, modifiers: Modifiers) {
    for state in [KeyState::Pressed, KeyState::Released] {
        host.send_key(KeyEvent {
            key: key.clone(),
            state,
            repeat: false,
            modifiers,
            text: text.map(str::to_owned),
        });
    }
}

fn press_named(host: &mut Host, key: NamedKey) {
    press(host, &Key::Named(key), None, Modifiers::NONE);
}

fn heard_since(host: &Host, first: usize) -> Vec<HostEventKind> {
    let events = &host.app().events[first..];
    events.iter().map(|event| event.kind.clone()).collect()
}

fn heard_while_open(host: &Host) -> Vec<HostEventKind> {
    heard_since(host, EVENTS_UNTIL_OPEN)
}

fn answered(button: Option<usize>, text: Option<&str>) -> HostEventKind {
    let text = text.map(str::to_owned);
    HostEventKind::ServiceReply {
        id: RequestId(1),
        result: ServiceResult::AlertAnswered(AlertAnswer { button, text }),
    }
}

fn changed(text: &str) -> HostEventKind {
    HostEventKind::AlertTextChanged {
        alert: RequestId(1),
        text: text.to_owned(),
    }
}

#[test]
fn a_press_that_opens_an_alert_is_cancelled_and_no_press_reaches_the_app_or_closes_it() {
    let mut host = asked_before_a_deletion();

    assert_eq!(
        heard_since(&host, EVENTS_UNTIL_ASKED),
        [HostEventKind::Pointer(PointerEvent {
            button: None,
            ..mouse(PointerPhase::Cancel)
        })]
    );
    let outcomes = [PointerPhase::Up, PointerPhase::Down, PointerPhase::Up]
        .map(|phase| host.send_pointer(mouse(phase)));

    assert_eq!(outcomes, [EventOutcome::Handled; 3]);
    assert_eq!(heard_while_open(&host), []);
    assert_eq!(
        host.platform_alert().map(|alert| alert.title.as_str()),
        Some("Fruit")
    );

    host.press_platform_alert_button(1);

    assert_eq!(heard_while_open(&host), [answered(Some(1), None)]);
    assert_eq!(host.platform_alert(), None);
}

#[test]
fn escape_presses_cancel_and_return_never_a_destructive_button() {
    let mut host = asked_before_a_deletion();

    press_named(&mut host, NamedKey::Enter);
    assert_eq!(heard_while_open(&host), []);
    press_named(&mut host, NamedKey::Escape);

    assert_eq!(heard_while_open(&host), [answered(Some(0), None)]);
}

#[test]
fn the_field_opens_with_its_text_selected_and_tells_the_app_all_its_text_at_each_change() {
    let mut host = asked_for_a_name();

    press(
        &mut host,
        &Key::Character("P".to_owned()),
        Some("P"),
        Modifiers::NONE,
    );
    host.commit_text("lums");
    press_named(&mut host, NamedKey::Backspace);
    press_named(&mut host, NamedKey::Enter);

    assert_eq!(
        heard_while_open(&host),
        [
            changed("P"),
            changed("Plums"),
            changed("Plum"),
            answered(Some(1), Some("Plum")),
        ]
    );
}

#[test]
fn return_does_nothing_while_the_app_refuses_the_text_and_select_all_types_over_it() {
    let mut host = asked_for_a_name();

    press_named(&mut host, NamedKey::Backspace);
    press_named(&mut host, NamedKey::Enter);

    assert_eq!(heard_while_open(&host), [changed("")]);
    let field = host
        .platform_alert()
        .and_then(|alert| alert.field.as_ref())
        .expect("the alert has a field");
    assert_eq!((field.text.as_str(), &field.check), ("", &refused()));

    host.commit_text("Figs");
    press(
        &mut host,
        &Key::Character("a".to_owned()),
        None,
        Modifiers::NONE.with(ModifierKey::Command),
    );
    host.commit_text("Plums");
    assert_eq!(
        heard_since(&host, EVENTS_UNTIL_OPEN + 1),
        [changed("Figs"), changed("Plums")]
    );
}

#[test]
fn a_wake_reaches_the_app_while_an_alert_is_open_and_the_app_can_close_it_then() {
    let mut host = asked_for_a_name();

    host.advance_time(Duration::from_millis(60));

    assert_eq!(
        heard_while_open(&host),
        [HostEventKind::Wake, answered(None, Some("Apples"))]
    );
    assert_eq!(host.platform_alert(), None);
}

#[test]
#[should_panic(expected = "can be pressed")]
fn a_disabled_button_cannot_be_pressed() {
    let mut host = asked_for_a_name();
    press_named(&mut host, NamedKey::Backspace);

    host.press_platform_alert_button(1);
}

#[test]
#[should_panic(expected = "asked a host that shows no alerts for one")]
fn an_alert_asked_of_a_host_that_shows_none_is_a_broken_promise() {
    let app = RecordingApp::responding(|_| vec![ask_for_a_name()]);

    TestHost::new(app, macos_desktop_state(Size::new(400.0, 300.0)));
}

#[test]
#[should_panic(expected = "said nothing of the text \"\" in the alert's field")]
fn a_changed_text_the_app_does_not_check_is_a_broken_promise() {
    let mut host = opened_by_a_press(RecordingApp::responding(|kind| match kind {
        HostEventKind::Pointer(pointer) if pointer.phase == PointerPhase::Down => {
            vec![ask_for_a_name()]
        }
        _ => Vec::new(),
    }));

    press_named(&mut host, NamedKey::Backspace);
}

const NAME_TEXT: InputContentType = InputContentType {
    multiline: false,
    autocorrect: false,
    spellcheck: false,
    capitalize: Capitalize::None,
    return_key: ReturnKey::Done,
};

#[test]
#[should_panic(expected = "started text input under an open alert")]
fn text_input_started_under_an_open_alert_is_a_broken_promise() {
    let mut host = opened_by_a_press(RecordingApp::responding(|kind| match kind {
        HostEventKind::WindowFocus(false) => {
            vec![HostRequest::TextInput(TextInputRequest::Start {
                content_type: NAME_TEXT,
                scroller: None,
            })]
        }
        _ => answers_to(kind, ask_for_a_name()),
    }));

    host.set_window_focus(false);
}

fn with_id(id: u64, asked: HostRequest) -> HostRequest {
    let HostRequest::Service { service, .. } = asked else {
        return asked;
    };
    HostRequest::Service {
        id: RequestId(id),
        service,
    }
}

const MENU: RequestId = RequestId(9);

fn ask_for_a_menu() -> HostRequest {
    HostRequest::Service {
        id: MENU,
        service: ServiceRequest::ShowMenu(PlatformMenu {
            label: "Fruit".to_owned(),
            anchor: MenuAnchor::Point(Point::new(30.0, 40.0)),
            entries: Vec::new(),
        }),
    }
}

fn showing_platform_menus_and_alerts() -> HostState {
    let mut state = showing_platform_alerts();
    state.abilities.menus = Menus::Platform;
    state
}

#[test]
fn a_press_the_menu_took_is_not_cancelled_again_by_the_alert_its_item_opens() {
    let app = RecordingApp::responding(|kind| match kind {
        HostEventKind::Pointer(pointer) if pointer.phase == PointerPhase::Down => {
            vec![ask_for_a_menu()]
        }
        HostEventKind::ServiceReply { id: MENU, .. } => vec![ask_for_a_name()],
        _ => Vec::new(),
    });
    let mut host = TestHost::new(app, showing_platform_menus_and_alerts());

    host.send_pointer(mouse(PointerPhase::Down));
    host.send_pointer(mouse(PointerPhase::Up));
    host.close_platform_menu();

    assert!(host.platform_alert().is_some());
    assert_eq!(
        heard_since(&host, 1),
        [
            HostEventKind::Pointer(mouse(PointerPhase::Down)),
            HostEventKind::Pointer(PointerEvent {
                button: None,
                ..mouse(PointerPhase::Cancel)
            }),
            HostEventKind::ServiceReply {
                id: MENU,
                result: ServiceResult::MenuClosed { chosen: None },
            },
        ]
    );
}

#[test]
fn a_menu_asked_for_while_an_alert_is_open_opens_once_the_alert_closed() {
    let app = RecordingApp::responding(|kind| match kind {
        HostEventKind::Started(_) => vec![ask_for_a_name()],
        HostEventKind::WindowFocus(true) => vec![ask_for_a_menu()],
        _ => Vec::new(),
    });
    let mut host = TestHost::new(app, showing_platform_menus_and_alerts());
    host.set_window_focus(true);
    assert_eq!(host.platform_menu(), None);

    host.press_platform_alert_button(0);

    assert!(host.platform_menu().is_some());
}

#[test]
fn an_alert_asked_for_while_a_menu_is_open_opens_once_the_menu_closed() {
    let app = RecordingApp::responding(|kind| match kind {
        HostEventKind::Started(_) => vec![ask_for_a_menu(), ask_for_a_name()],
        _ => Vec::new(),
    });
    let mut host = TestHost::new(app, showing_platform_menus_and_alerts());
    assert_eq!(host.platform_alert(), None);

    host.close_platform_menu();

    assert!(host.platform_alert().is_some());
}

#[test]
fn a_menu_asked_for_after_an_alert_in_the_same_call_opens_before_it() {
    let app = RecordingApp::responding(|kind| match kind {
        HostEventKind::Started(_) => vec![ask_for_a_name(), ask_for_a_menu()],
        _ => Vec::new(),
    });
    let mut host = TestHost::new(app, showing_platform_menus_and_alerts());
    assert!(host.platform_menu().is_some());
    assert_eq!(host.platform_alert(), None);

    host.close_platform_menu();

    assert!(host.platform_alert().is_some());
}

fn asked_for_two_alerts() -> Host {
    let app = RecordingApp::responding(|kind| match kind {
        HostEventKind::Started(_) => vec![
            with_id(1, show_alert(AlertButtonKind::Destructive, None)),
            with_id(2, ask_for_a_name()),
        ],
        HostEventKind::Wake => vec![HostRequest::CloseAlert(RequestId(2))],
        HostEventKind::WindowFocus(true) => {
            vec![HostRequest::WakeAt(HostTime(Duration::from_millis(50)))]
        }
        _ => Vec::new(),
    });
    TestHost::new(app, showing_platform_alerts())
}

#[test]
fn a_second_alert_opens_once_the_first_is_answered() {
    let mut host = asked_for_two_alerts();
    let has_a_field = |host: &Host| host.platform_alert().map(|alert| alert.field.is_some());
    assert_eq!(has_a_field(&host), Some(false));

    host.press_platform_alert_button(0);

    assert_eq!(has_a_field(&host), Some(true));
}

#[test]
fn an_alert_closed_while_it_waits_is_answered_with_no_button_and_never_opens() {
    let mut host = asked_for_two_alerts();
    host.set_window_focus(true);

    host.advance_time(Duration::from_millis(60));

    assert_eq!(
        heard_since(&host, 2),
        [
            HostEventKind::Wake,
            HostEventKind::ServiceReply {
                id: RequestId(2),
                result: ServiceResult::AlertAnswered(AlertAnswer {
                    button: None,
                    text: None,
                }),
            },
        ]
    );
    host.press_platform_alert_button(0);
    assert_eq!(host.platform_alert(), None);
}
