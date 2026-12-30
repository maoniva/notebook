use geometry::Point;
use host_apple::ScrollerHost;
use host_contract::{
    AlertAnswer, AlertButton, AlertButtonKind, DayPickers, DaysSinceEpoch, HostEventKind,
    HostRequest, MenuAnchor, Modifiers, PlatformAlert, PlatformDayPicker, PlatformMenu,
    PointerButton, PointerEvent, PointerId, PointerKind, PointerPhase, RequestId, ServiceFailure,
    ServiceRequest, ServiceResult, TextInputRequest,
};
use host_ios::IOS_ABILITIES;
use host_test_apps::RecordingApp;

use crate::support::{AT_START, LATER, starting_on_a_phone};

const THE_28_OF_DECEMBER_2026: DaysSinceEpoch = DaysSinceEpoch(20_815);
const THE_3_OF_JANUARY_2027: DaysSinceEpoch = DaysSinceEpoch(20_821);

fn picker(label: &str) -> PlatformDayPicker {
    PlatformDayPicker {
        label: label.to_owned(),
        day: THE_28_OF_DECEMBER_2026,
    }
}

const fn asked(id: u64, service: ServiceRequest) -> HostRequest {
    HostRequest::Service {
        id: RequestId(id),
        service,
    }
}

fn show(id: u64, label: &str) -> HostRequest {
    asked(id, ServiceRequest::ShowDayPicker(picker(label)))
}

const fn close(id: u64) -> HostRequest {
    HostRequest::CloseDayPicker(RequestId(id))
}

fn show_menu(id: u64) -> HostRequest {
    asked(
        id,
        ServiceRequest::ShowMenu(PlatformMenu {
            label: "Fruit".to_owned(),
            entries: Vec::new(),
            anchor: MenuAnchor::Point(Point::new(10.0, 10.0)),
        }),
    )
}

fn show_alert(id: u64) -> HostRequest {
    asked(
        id,
        ServiceRequest::ShowAlert(Box::new(PlatformAlert {
            title: "Delete Note?".to_owned(),
            message: None,
            field: None,
            buttons: vec![AlertButton {
                label: "Cancel".to_owned(),
                kind: AlertButtonKind::Cancel,
            }],
        })),
    )
}

fn asking(
    requests: impl Fn(&HostEventKind) -> Vec<HostRequest> + 'static,
) -> ScrollerHost<RecordingApp> {
    ScrollerHost::new(
        RecordingApp::responding(requests),
        starting_on_a_phone(),
        AT_START,
    )
}

fn asking_at_the_start_and_as_the_focus_goes(
    at_the_start: Vec<HostRequest>,
    as_the_focus_goes: Vec<HostRequest>,
) -> ScrollerHost<RecordingApp> {
    asking(move |kind| match kind {
        HostEventKind::Started(_) => at_the_start.clone(),
        HostEventKind::WindowFocus(false) => as_the_focus_goes.clone(),
        _ => Vec::new(),
    })
}

fn asking_at_the_start(requests: Vec<HostRequest>) -> ScrollerHost<RecordingApp> {
    asking_at_the_start_and_as_the_focus_goes(requests, Vec::new())
}

fn label_of_opened(host: &mut ScrollerHost<RecordingApp>) -> Option<String> {
    host.take_day_picker_to_open(LATER)
        .map(|picker| picker.label)
}

const fn answered(id: u64, day: Option<DaysSinceEpoch>) -> HostEventKind {
    HostEventKind::ServiceReply {
        id: RequestId(id),
        result: ServiceResult::DayPicked(day),
    }
}

const fn finger(phase: PointerPhase, button: Option<PointerButton>) -> PointerEvent {
    PointerEvent {
        pointer: PointerId(0),
        kind: PointerKind::Finger,
        phase,
        position: Point::new(30.0, 40.0),
        button,
        modifiers: Modifiers::NONE,
        told_late_by: std::time::Duration::ZERO,
    }
}

const PRESS: PointerEvent = finger(PointerPhase::Down, Some(PointerButton::Primary));
const LIFT: PointerEvent = finger(PointerPhase::Up, Some(PointerButton::Primary));

#[test]
fn the_ios_host_shows_the_app_s_day_pickers() {
    assert_eq!(IOS_ABILITIES.day_pickers, DayPickers::Platform);
}

#[test]
fn a_day_picker_opens_in_the_caller_s_own_turn_ends_the_press_and_is_answered_once() {
    let mut host = asking(|kind| match kind {
        HostEventKind::Pointer(pointer) if pointer.phase == PointerPhase::Down => {
            vec![show(1, "Written Date")]
        }
        _ => Vec::new(),
    });
    host.send_pointer(PRESS, LATER);
    host.end_layout_pass(LATER);

    assert!(host.take_day_pickers_to_follow().opens_next);
    assert_eq!(host.app().event_kinds().len(), 2);
    assert_eq!(
        host.take_day_picker_to_open(LATER),
        Some(picker("Written Date"))
    );
    assert!(!host.take_day_pickers_to_follow().opens_next);
    host.send_pointer(LIFT, LATER);
    host.day_picker_closed(Some(THE_3_OF_JANUARY_2027), LATER);
    host.day_picker_closed(None, LATER);

    assert_eq!(
        host.app().event_kinds()[2..],
        [
            HostEventKind::Pointer(finger(PointerPhase::Cancel, None)),
            answered(1, Some(THE_3_OF_JANUARY_2027)),
        ]
    );
}

#[test]
fn a_menu_opens_first_then_an_alert_then_a_day_picker_when_all_are_asked_for_in_one_call() {
    let mut host = asking_at_the_start(vec![show(1, "Written Date"), show_alert(2), show_menu(3)]);

    assert_eq!(label_of_opened(&mut host), None);
    assert!(host.take_menu_to_open(LATER).is_some());
    assert_eq!(label_of_opened(&mut host), None);
    host.menu_closed(None, LATER);

    assert_eq!(label_of_opened(&mut host), None);
    assert!(host.take_alert_to_open(LATER).is_some());
    assert_eq!(label_of_opened(&mut host), None);
    host.alert_closed(AlertAnswer::default(), LATER);

    assert!(host.take_day_pickers_to_follow().opens_next);
    assert_eq!(label_of_opened(&mut host).as_deref(), Some("Written Date"));
}

#[test]
fn a_menu_and_an_alert_asked_for_while_a_day_picker_is_open_wait_until_it_closed() {
    let mut host = asking_at_the_start_and_as_the_focus_goes(
        vec![show(1, "Written Date")],
        vec![show_menu(2), show_alert(3)],
    );
    host.take_day_picker_to_open(LATER);
    host.set_focus(false, LATER);

    assert!(!host.take_menus_to_follow().opens_next);
    assert_eq!(host.take_menu_to_open(LATER), None);
    assert_eq!(host.take_alert_to_open(LATER), None);
    host.day_picker_closed(None, LATER);

    assert!(host.take_menu_to_open(LATER).is_some());
    host.menu_closed(None, LATER);
    assert!(host.take_alert_to_open(LATER).is_some());
}

#[test]
fn an_alert_asked_for_while_a_day_picker_is_open_waits_until_it_closed() {
    let mut host = asking_at_the_start_and_as_the_focus_goes(
        vec![show(1, "Written Date")],
        vec![show_alert(2)],
    );
    host.take_day_picker_to_open(LATER);
    host.set_focus(false, LATER);

    assert!(!host.take_alerts_to_follow().opens_next);
    assert_eq!(host.take_alert_to_open(LATER), None);
    host.day_picker_closed(None, LATER);

    assert!(host.take_alerts_to_follow().opens_next);
    assert!(host.take_alert_to_open(LATER).is_some());
}

#[test]
fn a_day_picker_opens_once_the_platform_was_told_of_the_app_s_text_input_and_sheet() {
    let mut host = asking_at_the_start(vec![
        show(1, "Written Date"),
        HostRequest::TextInput(TextInputRequest::Stop),
        HostRequest::ShowSheet { height: 300.0 },
    ]);

    assert_eq!(label_of_opened(&mut host), None);
    host.take_text_input_requests();
    assert!(!host.take_day_pickers_to_follow().opens_next);
    assert_eq!(label_of_opened(&mut host), None);
    host.take_sheet_change();

    assert!(host.take_day_pickers_to_follow().opens_next);
    assert_eq!(label_of_opened(&mut host).as_deref(), Some("Written Date"));
}

#[test]
fn the_app_closes_a_day_picker_that_is_open_and_one_that_waits_never_opens() {
    let mut host = asking_at_the_start_and_as_the_focus_goes(
        vec![show(1, "First"), show(2, "Second")],
        vec![close(1), close(2)],
    );
    host.take_day_picker_to_open(LATER);

    host.set_focus(false, LATER);

    assert!(host.take_day_pickers_to_follow().closes_open);
    assert!(!host.take_day_pickers_to_follow().closes_open);
    assert_eq!(host.app().event_kinds()[2..], [answered(2, None)]);
    host.day_picker_closed(None, LATER);
    assert_eq!(host.app().event_kinds()[3..], [answered(1, None)]);
    assert_eq!(label_of_opened(&mut host), None);
}

#[test]
fn a_day_picker_the_app_closed_is_answered_with_no_day_though_done_was_pressed_before() {
    let mut host =
        asking_at_the_start_and_as_the_focus_goes(vec![show(1, "Written Date")], vec![close(1)]);
    host.take_day_picker_to_open(LATER);

    host.set_focus(false, LATER);
    assert!(host.take_day_pickers_to_follow().closes_open);
    host.day_picker_closed(Some(THE_3_OF_JANUARY_2027), LATER);

    assert_eq!(host.app().event_kinds()[2..], [answered(1, None)]);
}

#[test]
fn a_day_picker_the_app_closes_as_its_press_ends_is_answered_and_never_opened() {
    let mut host = asking(|kind| match kind {
        HostEventKind::Pointer(pointer) if pointer.phase == PointerPhase::Down => {
            vec![show(1, "First"), show(2, "Second")]
        }
        HostEventKind::Pointer(pointer) if pointer.phase == PointerPhase::Cancel => vec![close(1)],
        _ => Vec::new(),
    });
    host.send_pointer(PRESS, LATER);

    assert_eq!(label_of_opened(&mut host), None);
    assert_eq!(host.app().event_kinds()[3..], [answered(1, None)]);
    assert_eq!(label_of_opened(&mut host).as_deref(), Some("Second"));
}

#[test]
fn a_day_picker_is_the_platform_s_from_the_app_s_asking_until_it_could_not_be_shown() {
    let mut host = asking_at_the_start(vec![show(1, "Written Date")]);
    let waiting = host.has_shown_by_platform();
    host.take_day_picker_to_open(LATER);
    let open = host.has_shown_by_platform();

    host.day_picker_not_shown(LATER);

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
