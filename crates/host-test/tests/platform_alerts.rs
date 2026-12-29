use std::time::Duration;

use geometry::{Point, Size};
use host_contract::{
    AlertAnswer, AlertButton, AlertButtonKind, AlertField, AlertFieldCheck, Alerts, EventOutcome,
    HostEventKind, HostRequest, HostState, Key, KeyEvent, KeyState, ModifierKey, Modifiers,
    NamedKey, PlatformAlert, PointerButton, PointerEvent, PointerId, PointerKind, PointerPhase,
    RequestId, ServiceRequest, ServiceResult,
};
use host_test::{TestHost, macos_desktop_state};

use crate::recording_app::RecordingApp;

type Host = TestHost<RecordingApp>;

fn showing_platform_alerts() -> HostState {
    let mut state = macos_desktop_state(Size::new(400.0, 300.0));
    state.abilities.alerts = Alerts::Platform;
    state
}

const fn accepted() -> AlertFieldCheck {
    AlertFieldCheck {
        accepted: true,
        problem: None,
    }
}

fn refused() -> AlertFieldCheck {
    AlertFieldCheck {
        accepted: false,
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
        service: ServiceRequest::ShowAlert(PlatformAlert {
            title: "Fruit".to_owned(),
            message: None,
            field,
            buttons: vec![
                button("Cancel", AlertButtonKind::Cancel),
                button("Go On", confirm),
            ],
        }),
    }
}

fn ask_for_a_name() -> HostRequest {
    show_alert(
        AlertButtonKind::Default,
        Some(AlertField {
            text: "Apples".to_owned(),
            placeholder: "Name".to_owned(),
            label: "Name".to_owned(),
            check: accepted(),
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
                accepted()
            };
            vec![HostRequest::AlertFieldChecked(*alert, check)]
        }
        HostEventKind::Wake => vec![HostRequest::CloseAlert(RequestId(1))],
        HostEventKind::WindowFocus(true) => vec![HostRequest::WakeAt(host_contract::HostTime(
            Duration::from_millis(50),
        ))],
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

const EVENTS_UNTIL_OPEN: usize = 4;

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
        heard_since(&host, 3),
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
