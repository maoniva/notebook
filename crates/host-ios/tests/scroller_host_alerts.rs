use std::time::Duration;

use geometry::Point;
use host_apple::ScrollerHost;
use host_contract::{
    AlertAnswer, AlertButton, AlertButtonKind, AlertField, AlertFieldCheck, Alerts, HostEventKind,
    HostRequest, HostTime, MenuAnchor, Modifiers, PlatformAlert, PlatformMenu, PlatformMenuEntry,
    PointerButton, PointerEvent, PointerId, PointerKind, PointerPhase, RequestId, ServiceFailure,
    ServiceRequest, ServiceResult, TextInputRequest,
};
use host_ios::IOS_ABILITIES;
use host_test_apps::RecordingApp;

use crate::support::{AT_START, LATER, starting_on_a_phone};

const AT_500: HostTime = HostTime(Duration::from_millis(500));

fn alert(title: &str) -> PlatformAlert {
    PlatformAlert {
        title: title.to_owned(),
        message: None,
        field: Some(AlertField {
            text: "Garden".to_owned(),
            placeholder: "Name".to_owned(),
            label: "Notebook name".to_owned(),
            check: AlertFieldCheck::Accepted,
        }),
        buttons: vec![AlertButton {
            label: "Cancel".to_owned(),
            kind: AlertButtonKind::Cancel,
        }],
    }
}

fn menu() -> PlatformMenu {
    PlatformMenu {
        label: "Fruit".to_owned(),
        entries: vec![PlatformMenuEntry::Separator],
        anchor: MenuAnchor::Point(Point::new(10.0, 10.0)),
    }
}

fn show(id: u64, title: &str) -> HostRequest {
    HostRequest::Service {
        id: RequestId(id),
        service: ServiceRequest::ShowAlert(Box::new(alert(title))),
    }
}

fn show_menu(id: u64) -> HostRequest {
    HostRequest::Service {
        id: RequestId(id),
        service: ServiceRequest::ShowMenu(menu()),
    }
}

const fn close(id: u64) -> HostRequest {
    HostRequest::CloseAlert(RequestId(id))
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

fn asking_at_the_start(requests: Vec<HostRequest>) -> ScrollerHost<RecordingApp> {
    asking(move |kind| match kind {
        HostEventKind::Started(_) => requests.clone(),
        _ => Vec::new(),
    })
}

fn closing_as_the_focus_goes(
    asked: Vec<HostRequest>,
    closed: Vec<HostRequest>,
) -> ScrollerHost<RecordingApp> {
    asking(move |kind| match kind {
        HostEventKind::Started(_) => asked.clone(),
        HostEventKind::WindowFocus(false) => closed.clone(),
        _ => Vec::new(),
    })
}

fn title_of_opened(host: &mut ScrollerHost<RecordingApp>) -> Option<String> {
    host.take_alert_to_open(LATER).map(|alert| alert.title)
}

fn answered(id: u64, button: Option<usize>, text: Option<&str>) -> HostEventKind {
    HostEventKind::ServiceReply {
        id: RequestId(id),
        result: ServiceResult::AlertAnswered(answer(button, text)),
    }
}

fn answer(button: Option<usize>, text: Option<&str>) -> AlertAnswer {
    AlertAnswer {
        button,
        text: text.map(str::to_owned),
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
        told_late_by: Duration::ZERO,
    }
}

const PRESS: PointerEvent = finger(PointerPhase::Down, Some(PointerButton::Primary));
const LIFT: PointerEvent = finger(PointerPhase::Up, Some(PointerButton::Primary));

#[test]
fn the_ios_host_shows_the_app_s_alerts() {
    assert_eq!(IOS_ABILITIES.alerts, Alerts::Platform);
}

#[test]
fn an_alert_opens_in_the_caller_s_own_turn_ends_the_press_and_is_answered_once() {
    let mut host = asking(|kind| match kind {
        HostEventKind::Pointer(pointer) if pointer.phase == PointerPhase::Down => {
            vec![show(1, "Delete Note?")]
        }
        _ => Vec::new(),
    });
    host.send_pointer(PRESS, LATER);
    host.end_layout_pass(LATER);

    assert!(host.take_alerts_to_follow().opens_next);
    assert_eq!(host.app().event_kinds().len(), 2);
    assert_eq!(host.take_alert_to_open(LATER), Some(alert("Delete Note?")));
    assert!(!host.take_alerts_to_follow().opens_next);
    host.send_pointer(LIFT, AT_500);
    host.alert_closed(answer(Some(1), Some("Garden")), AT_500);
    host.alert_closed(answer(None, None), AT_500);

    assert_eq!(
        host.app().event_kinds()[2..],
        [
            HostEventKind::Pointer(finger(PointerPhase::Cancel, None)),
            answered(1, Some(1), Some("Garden")),
        ]
    );
}

#[test]
fn a_second_alert_waits_until_the_first_closed() {
    let mut host = asking_at_the_start(vec![show(1, "First"), show(2, "Second")]);

    assert_eq!(title_of_opened(&mut host).as_deref(), Some("First"));
    assert_eq!(title_of_opened(&mut host), None);
    host.alert_closed(answer(None, None), LATER);

    assert_eq!(title_of_opened(&mut host).as_deref(), Some("Second"));
}

#[test]
fn a_menu_asked_for_in_the_same_call_opens_before_the_alert_whichever_came_first() {
    for requests in [
        vec![show(1, "Alert"), show_menu(2)],
        vec![show_menu(2), show(1, "Alert")],
    ] {
        let mut host = asking_at_the_start(requests);

        assert_eq!(title_of_opened(&mut host), None);
        assert_eq!(host.take_menu_to_open(LATER), Some(menu()));
        assert_eq!(title_of_opened(&mut host), None);
        host.menu_closed(None, LATER);

        assert_eq!(title_of_opened(&mut host).as_deref(), Some("Alert"));
    }
}

#[test]
fn a_menu_asked_for_while_an_alert_is_open_waits_until_it_closed() {
    let mut host = asking(|kind| match kind {
        HostEventKind::Started(_) => vec![show(1, "Alert")],
        HostEventKind::WindowFocus(false) => vec![show_menu(2)],
        _ => Vec::new(),
    });
    host.take_alert_to_open(LATER);
    host.set_focus(false, LATER);

    assert!(!host.take_menus_to_follow().opens_next);
    assert_eq!(host.take_menu_to_open(LATER), None);
    host.alert_closed(answer(None, None), LATER);

    assert!(host.take_menus_to_follow().opens_next);
    assert_eq!(host.take_menu_to_open(LATER), Some(menu()));
}

#[test]
fn an_alert_opens_once_the_platform_was_told_that_the_app_s_text_input_stopped() {
    let mut host = asking_at_the_start(vec![
        show(1, "Alert"),
        HostRequest::TextInput(TextInputRequest::Stop),
    ]);

    assert!(!host.take_alerts_to_follow().opens_next);
    assert_eq!(title_of_opened(&mut host), None);
    host.take_text_input_requests();

    assert!(host.take_alerts_to_follow().opens_next);
    assert_eq!(title_of_opened(&mut host).as_deref(), Some("Alert"));
}

#[test]
fn an_alert_opens_once_the_platform_was_told_that_the_app_s_sheet_changed() {
    for change in [
        HostRequest::ShowSheet { height: 200.0 },
        HostRequest::CloseSheet,
    ] {
        let mut host = asking(move |kind| match kind {
            HostEventKind::Started(_) => vec![HostRequest::ShowSheet { height: 300.0 }],
            HostEventKind::WindowFocus(false) => vec![show(1, "Alert"), change.clone()],
            _ => Vec::new(),
        });
        host.take_sheet_change();
        host.set_focus(false, LATER);

        assert!(!host.take_alerts_to_follow().opens_next);
        assert_eq!(title_of_opened(&mut host), None);
        host.take_sheet_change();

        assert!(host.take_alerts_to_follow().opens_next);
        assert_eq!(title_of_opened(&mut host).as_deref(), Some("Alert"));
    }
}

#[test]
fn the_app_closes_an_alert_that_is_open_and_one_that_waits_never_opens() {
    let mut host = closing_as_the_focus_goes(
        vec![show(1, "First"), show(2, "Second")],
        vec![close(1), close(2)],
    );
    host.take_alert_to_open(LATER);

    host.set_focus(false, LATER);

    assert!(host.take_alerts_to_follow().closes_open);
    assert!(!host.take_alerts_to_follow().closes_open);
    assert_eq!(host.app().event_kinds()[2..], [answered(2, None, None)]);
    host.alert_closed(answer(None, Some("Garden")), AT_500);
    assert_eq!(
        host.app().event_kinds()[3..],
        [answered(1, None, Some("Garden"))]
    );
    assert_eq!(title_of_opened(&mut host), None);
}

#[test]
fn an_alert_the_app_closes_as_its_press_ends_is_answered_and_never_opened() {
    let mut host = asking(|kind| match kind {
        HostEventKind::Pointer(pointer) if pointer.phase == PointerPhase::Down => {
            vec![show(1, "First"), show(2, "Second")]
        }
        HostEventKind::Pointer(pointer) if pointer.phase == PointerPhase::Cancel => vec![close(1)],
        _ => Vec::new(),
    });
    host.send_pointer(PRESS, LATER);

    assert_eq!(title_of_opened(&mut host), None);
    assert_eq!(host.app().event_kinds()[3..], [answered(1, None, None)]);
    assert!(host.take_alerts_to_follow().opens_next);
    assert_eq!(title_of_opened(&mut host).as_deref(), Some("Second"));
}

#[test]
fn each_change_of_the_field_is_told_whole_and_answered_with_what_the_app_says_of_it() {
    let taken = AlertFieldCheck::Refused {
        problem: Some("Taken".to_owned()),
    };
    let says = taken.clone();
    let mut host = asking(move |kind| match kind {
        HostEventKind::Started(_) => vec![show(1, "Rename Notebook")],
        HostEventKind::AlertTextChanged { alert, text } if text == "Trees" => {
            vec![HostRequest::AlertFieldChecked(*alert, says.clone())]
        }
        HostEventKind::AlertTextChanged { alert, .. } => vec![HostRequest::AlertFieldChecked(
            *alert,
            AlertFieldCheck::Accepted,
        )],
        _ => Vec::new(),
    });
    host.take_alert_to_open(LATER);

    assert_eq!(
        host.alert_text_changed("Trees".to_owned(), LATER),
        Some(taken)
    );
    assert_eq!(
        host.alert_text_changed("Tree".to_owned(), LATER),
        Some(AlertFieldCheck::Accepted)
    );
    host.alert_closed(answer(None, Some("Tree")), LATER);
    assert_eq!(host.alert_text_changed("Late".to_owned(), LATER), None);

    assert_eq!(
        host.app().event_kinds()[1..],
        [
            HostEventKind::AlertTextChanged {
                alert: RequestId(1),
                text: "Trees".to_owned()
            },
            HostEventKind::AlertTextChanged {
                alert: RequestId(1),
                text: "Tree".to_owned()
            },
            answered(1, None, Some("Tree")),
        ]
    );
}

#[test]
fn an_alert_is_the_platform_s_from_the_app_s_asking_until_it_could_not_be_shown() {
    let mut host = asking_at_the_start(vec![show(1, "Alert")]);
    let waiting = host.has_platform_menu_or_alert();
    host.take_alert_to_open(LATER);
    let open = host.has_platform_menu_or_alert();

    host.alert_not_shown(LATER);

    assert_eq!(
        (waiting, open, host.has_platform_menu_or_alert()),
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
