use std::time::Duration;

use geometry::{Point, Size};
use host_contract::{
    Alerts, Capitalize, DayPickers, DaysSinceEpoch, EventOutcome, HostEventKind, HostRequest,
    HostState, InputContentType, Key, KeyEvent, KeyState, MenuAnchor, Menus, Modifiers, NamedKey,
    PlatformAlert, PlatformDayPicker, PlatformMenu, PointerButton, PointerEvent, PointerId,
    PointerKind, PointerPhase, RequestId, ReturnKey, ServiceRequest, ServiceResult,
    TextInputRequest,
};
use host_test::{TestHost, ios_state};

use crate::recording_app::RecordingApp;

type Host = TestHost<RecordingApp>;

const PICKER: RequestId = RequestId(1);
const OPENED_BEFORE_IT: RequestId = RequestId(2);
const PRESSED_AT: Point = Point::new(30.0, 40.0);
const THE_29TH: DaysSinceEpoch = DaysSinceEpoch(20_816);
const THE_31ST: DaysSinceEpoch = DaysSinceEpoch(20_818);

fn showing_platform_day_pickers() -> HostState {
    let mut state = ios_state(Size::new(400.0, 800.0));
    state.abilities.menus = Menus::Platform;
    state.abilities.alerts = Alerts::Platform;
    state.abilities.day_pickers = DayPickers::Platform;
    state
}

const fn asked(id: RequestId, service: ServiceRequest) -> HostRequest {
    HostRequest::Service { id, service }
}

fn picked_on() -> PlatformDayPicker {
    PlatformDayPicker {
        label: "Picked On".to_owned(),
        day: THE_29TH,
    }
}

fn ask_for_a_day() -> HostRequest {
    asked(PICKER, ServiceRequest::ShowDayPicker(picked_on()))
}

fn answers_to(kind: &HostEventKind) -> Vec<HostRequest> {
    match kind {
        HostEventKind::Pointer(pointer) if pointer.phase == PointerPhase::Down => {
            vec![ask_for_a_day()]
        }
        HostEventKind::WindowFocus(false) => vec![HostRequest::CloseDayPicker(PICKER)],
        HostEventKind::WindowFocus(true) => {
            vec![HostRequest::TextInput(TextInputRequest::Start {
                content_type: InputContentType {
                    multiline: false,
                    autocorrect: false,
                    spellcheck: false,
                    capitalize: Capitalize::None,
                    return_key: ReturnKey::Done,
                },
                scroller: None,
            })]
        }
        _ => Vec::new(),
    }
}

const fn finger(phase: PointerPhase) -> PointerEvent {
    PointerEvent {
        pointer: PointerId(1),
        kind: PointerKind::Finger,
        phase,
        position: PRESSED_AT,
        button: Some(PointerButton::Primary),
        modifiers: Modifiers::NONE,
        told_late_by: Duration::ZERO,
    }
}

fn opened_by_a_touch() -> Host {
    let app = RecordingApp::responding(answers_to);
    let mut host = TestHost::new(app, showing_platform_day_pickers());
    host.send_pointer(finger(PointerPhase::Down));
    host
}

fn heard_since(host: &Host, first: usize) -> Vec<HostEventKind> {
    let events = &host.app().events[first..];
    events.iter().map(|event| event.kind.clone()).collect()
}

const EVENTS_UNTIL_ASKED: usize = 2;
const EVENTS_UNTIL_OPEN: usize = EVENTS_UNTIL_ASKED + 1;

const fn picked(day: Option<DaysSinceEpoch>) -> HostEventKind {
    HostEventKind::ServiceReply {
        id: PICKER,
        result: ServiceResult::DayPicked(day),
    }
}

#[test]
fn a_touch_that_opens_a_day_picker_is_cancelled_and_nothing_reaches_the_app_until_it_closes() {
    let mut host = opened_by_a_touch();

    assert_eq!(host.platform_day_picker(), Some(&picked_on()));
    assert_eq!(
        heard_since(&host, EVENTS_UNTIL_ASKED),
        [HostEventKind::Pointer(PointerEvent {
            button: None,
            ..finger(PointerPhase::Cancel)
        })]
    );
    let touches = [PointerPhase::Up, PointerPhase::Down, PointerPhase::Up]
        .map(|phase| host.send_pointer(finger(phase)));
    let keys = [KeyState::Pressed, KeyState::Released].map(|state| {
        host.send_key(KeyEvent {
            key: Key::Named(NamedKey::Enter),
            state,
            repeat: false,
            modifiers: Modifiers::NONE,
            text: None,
        })
    });

    assert_eq!(touches, [EventOutcome::Handled; 3]);
    assert_eq!(keys, [Some(EventOutcome::Handled); 2]);
    assert_eq!(heard_since(&host, EVENTS_UNTIL_OPEN), []);
    assert_eq!(host.platform_day_picker(), Some(&picked_on()));
}

#[test]
fn a_day_picked_is_told_to_the_app_only_once_done_is_pressed() {
    let mut host = opened_by_a_touch();

    host.pick_platform_day(THE_31ST);
    assert_eq!(heard_since(&host, EVENTS_UNTIL_OPEN), []);
    assert_eq!(
        host.platform_day_picker().map(|picker| picker.day),
        Some(THE_31ST)
    );
    host.press_done_in_platform_day_picker();

    assert_eq!(
        heard_since(&host, EVENTS_UNTIL_OPEN),
        [picked(Some(THE_31ST))]
    );
    assert_eq!(host.platform_day_picker(), None);
}

#[test]
fn a_day_picker_given_up_tells_the_app_no_day() {
    let mut host = opened_by_a_touch();

    host.pick_platform_day(THE_31ST);
    host.give_up_platform_day_picker();

    assert_eq!(heard_since(&host, EVENTS_UNTIL_OPEN), [picked(None)]);
    assert_eq!(host.platform_day_picker(), None);
}

#[test]
fn a_day_picker_the_app_closes_is_answered_with_no_day() {
    let mut host = opened_by_a_touch();

    host.set_window_focus(false);

    assert_eq!(
        heard_since(&host, EVENTS_UNTIL_OPEN),
        [HostEventKind::WindowFocus(false), picked(None)]
    );
    assert_eq!(host.platform_day_picker(), None);
}

#[test]
#[should_panic(expected = "started text input under an open day picker")]
fn text_input_started_under_an_open_day_picker_is_a_broken_promise() {
    opened_by_a_touch().set_window_focus(true);
}

#[test]
#[should_panic(expected = "asked a host that shows no day pickers for one")]
fn a_day_picker_asked_of_a_host_that_shows_none_is_a_broken_promise() {
    let app = RecordingApp::responding(|_| vec![ask_for_a_day()]);

    TestHost::new(app, ios_state(Size::new(400.0, 800.0)));
}

fn host_asked_at_the_start_for(first: fn() -> ServiceRequest) -> Host {
    let app = RecordingApp::responding(move |kind| match kind {
        HostEventKind::Started(_) => vec![asked(OPENED_BEFORE_IT, first()), ask_for_a_day()],
        _ => Vec::new(),
    });
    TestHost::new(app, showing_platform_day_pickers())
}

#[test]
fn a_day_picker_opens_once_the_menu_it_was_asked_from_closed() {
    let mut host = host_asked_at_the_start_for(|| {
        ServiceRequest::ShowMenu(PlatformMenu {
            label: "Fruit".to_owned(),
            anchor: MenuAnchor::Point(PRESSED_AT),
            entries: Vec::new(),
        })
    });
    assert_eq!(host.platform_day_picker(), None);

    host.close_platform_menu();

    assert_eq!(host.platform_day_picker(), Some(&picked_on()));
}

#[test]
fn a_day_picker_opens_once_the_alert_before_it_closed() {
    let mut host = host_asked_at_the_start_for(|| {
        ServiceRequest::ShowAlert(Box::new(PlatformAlert {
            title: "Fruit".to_owned(),
            message: None,
            field: None,
            buttons: vec![host_contract::AlertButton {
                label: "Cancel".to_owned(),
                kind: host_contract::AlertButtonKind::Cancel,
            }],
        }))
    });
    assert_eq!(host.platform_day_picker(), None);

    host.press_platform_alert_button(0);

    assert_eq!(host.platform_day_picker(), Some(&picked_on()));
}
