use std::time::Duration;

use geometry::Point;
use host_apple::{ScrollerHost, StartingState};
use host_contract::{
    AlertAnswer, AlertButton, AlertButtonKind, AlertField, AlertFieldCheck, Alerts, HostEventKind,
    HostRequest, HostTime, MenuAnchor, PlatformAlert, PlatformMenu, PlatformMenuEntry, RequestId,
    ServiceRequest, ServiceResult,
};
use host_macos::{MACOS_ABILITIES, take_shown_by_platform_dropping_the_sheet};
use host_test_apps::RecordingApp;

use crate::support::{AT_START, WINDOW, preferences};

const AT_100: HostTime = HostTime(Duration::from_millis(100));

fn rename_alert() -> PlatformAlert {
    PlatformAlert {
        title: "Rename Notebook".to_owned(),
        message: None,
        field: Some(AlertField {
            text: "Garden".to_owned(),
            placeholder: "Name".to_owned(),
            label: "Notebook name".to_owned(),
            check: AlertFieldCheck::Accepted,
        }),
        buttons: vec![
            AlertButton {
                label: "Cancel".to_owned(),
                kind: AlertButtonKind::Cancel,
            },
            AlertButton {
                label: "Rename".to_owned(),
                kind: AlertButtonKind::Default,
            },
        ],
    }
}

fn menu() -> PlatformMenu {
    PlatformMenu {
        label: "Fruit".to_owned(),
        entries: vec![PlatformMenuEntry::Separator],
        anchor: MenuAnchor::Point(Point::new(10.0, 10.0)),
    }
}

fn show_alert(id: u64) -> HostRequest {
    HostRequest::Service {
        id: RequestId(id),
        service: ServiceRequest::ShowAlert(Box::new(rename_alert())),
    }
}

fn show_menu(id: u64) -> HostRequest {
    HostRequest::Service {
        id: RequestId(id),
        service: ServiceRequest::ShowMenu(menu()),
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

const fn answered(id: u64, answer: AlertAnswer) -> HostEventKind {
    HostEventKind::ServiceReply {
        id: RequestId(id),
        result: ServiceResult::AlertAnswered(answer),
    }
}

#[test]
fn the_macos_host_shows_the_app_s_alerts() {
    assert_eq!(MACOS_ABILITIES.alerts, Alerts::Platform);
}

#[test]
fn an_alert_opens_though_the_app_asked_for_a_sheet_the_mac_does_not_show() {
    let mut host = asking(|kind| match kind {
        HostEventKind::Started(_) => vec![HostRequest::ShowSheet { height: 300.0 }, show_alert(1)],
        _ => Vec::new(),
    });

    let to_follow = take_shown_by_platform_dropping_the_sheet(&mut host);

    assert!(to_follow.alerts.opens_next);
    assert_eq!(host.take_alert_to_open(AT_100), Some(rename_alert()));
}

#[test]
fn a_menu_asked_for_with_an_alert_opens_first() {
    let mut host = asking(|kind| match kind {
        HostEventKind::Started(_) => vec![show_alert(1), show_menu(2)],
        _ => Vec::new(),
    });

    let at_first = take_shown_by_platform_dropping_the_sheet(&mut host);
    assert!(at_first.menus.opens_next);
    assert!(!at_first.alerts.opens_next);
    assert_eq!(host.take_menu_to_open(AT_100), Some(menu()));
    host.menu_closed(None, AT_100);

    assert!(
        take_shown_by_platform_dropping_the_sheet(&mut host)
            .alerts
            .opens_next
    );
}

#[test]
fn a_taken_name_is_refused_as_it_is_typed_and_an_accepted_one_is_answered() {
    let taken = AlertFieldCheck::Refused {
        problem: Some("“Trees” is taken.".to_owned()),
    };
    let said = taken.clone();
    let mut host = asking(move |kind| match kind {
        HostEventKind::Started(_) => vec![show_alert(1)],
        HostEventKind::AlertTextChanged { alert, text } => {
            let check = if text == "Trees" {
                said.clone()
            } else {
                AlertFieldCheck::Accepted
            };
            vec![HostRequest::AlertFieldChecked(*alert, check)]
        }
        _ => Vec::new(),
    });
    host.take_alert_to_open(AT_100);

    assert_eq!(
        host.alert_text_changed("Trees".to_owned(), AT_100),
        Some(taken)
    );
    assert_eq!(
        host.alert_text_changed("Tree".to_owned(), AT_100),
        Some(AlertFieldCheck::Accepted)
    );
}

#[test]
fn the_app_s_closing_of_an_alert_ends_the_open_one_and_drops_the_one_that_waits() {
    let mut host = asking(|kind| match kind {
        HostEventKind::Started(_) => vec![show_alert(1), show_alert(2)],
        HostEventKind::WindowFocus(false) => vec![
            HostRequest::CloseAlert(RequestId(1)),
            HostRequest::CloseAlert(RequestId(2)),
        ],
        _ => Vec::new(),
    });
    host.take_alert_to_open(AT_100);

    host.set_focus(false, AT_100);

    assert!(
        take_shown_by_platform_dropping_the_sheet(&mut host)
            .alerts
            .closes_open
    );
    let closed_by_the_host = AlertAnswer {
        button: None,
        text: Some("Garden".to_owned()),
    };
    host.alert_closed(closed_by_the_host.clone(), AT_100);
    assert_eq!(
        host.app().event_kinds()[2..],
        [
            answered(2, AlertAnswer::default()),
            answered(1, closed_by_the_host),
        ]
    );
    assert_eq!(host.take_alert_to_open(AT_100), None);
}
