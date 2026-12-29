use drawing::DisplayList;
use geometry::{Point, Rect, Size};
use host_apple::ScrollerHost;
use host_contract::{
    HeldRow, HeldRowId, HeldRows, HostEventKind, HostRequest, Lifecycle, MenuAnchor, PlatformMenu,
    RequestId, ServiceRequest, ServiceResult,
};
use host_ios::IOS_ABILITIES;
use host_test_apps::RecordingApp;

use crate::support::{AT_START, LATER, starting_on_a_phone};

const HELD: HeldRowId = HeldRowId { list: 3, row: 7 };
const HELD_AT: Point = Point::new(30.0, 40.0);
const ROW: Rect = Rect::new(Point::new(12.0, 20.0), Size::new(351.0, 64.0));

const fn row() -> HeldRow {
    HeldRow {
        id: HELD,
        rect: ROW,
        corner_radius: 16.0,
        display_list: DisplayList::new(),
    }
}

fn menu() -> PlatformMenu {
    PlatformMenu {
        label: "Monday".to_owned(),
        entries: Vec::new(),
        anchor: MenuAnchor::Point(HELD_AT),
    }
}

fn show_menu() -> HostRequest {
    HostRequest::Service {
        id: RequestId(1),
        service: ServiceRequest::ShowMenu(menu()),
    }
}

fn holding_a_row(asked_in_the_frame: Vec<HostRequest>) -> ScrollerHost<RecordingApp> {
    let mut app = RecordingApp::responding(|kind| match kind {
        HostEventKind::HeldRowLifted { .. } => vec![HostRequest::Frame],
        _ => Vec::new(),
    });
    app.held_row = Some(row());
    app.requests_in_next_frame = asked_in_the_frame;
    ScrollerHost::new(app, starting_on_a_phone(), AT_START)
}

const LIFTED: HostEventKind = HostEventKind::HeldRowLifted {
    id: HELD,
    at: HELD_AT,
};

#[test]
fn the_ios_host_says_the_platform_lifts_held_rows() {
    assert_eq!(IOS_ABILITIES.held_rows, HeldRows::LiftedByPlatform);
}

#[test]
fn lifting_a_row_gives_the_menu_the_app_asks_for_in_its_frame_and_leaves_a_frame_to_show() {
    let mut host = holding_a_row(vec![show_menu()]);
    assert_eq!(host.held_row(), Some(row()));

    let opened = host.lift_held_row(HELD, HELD_AT, LATER);

    assert_eq!(opened, Some(menu()));
    assert_eq!(host.app().event_kinds()[1..], [LIFTED]);
    assert!(host.wants_frame());
    assert_eq!(host.held_row(), None);
}

#[test]
fn a_lifted_row_whose_menu_the_app_does_not_ask_for_is_told_to_be_back() {
    let mut host = holding_a_row(Vec::new());

    let opened = host.lift_held_row(HELD, HELD_AT, LATER);

    assert_eq!(opened, None);
    assert_eq!(
        host.app().event_kinds()[1..],
        [LIFTED, HostEventKind::LiftedRowBack]
    );
}

#[test]
fn no_row_is_lifted_once_another_finger_asked_for_a_menu() {
    let mut app = RecordingApp::responding(|kind| match kind {
        HostEventKind::Lifecycle(_) => vec![show_menu()],
        _ => Vec::new(),
    });
    app.held_row = Some(row());
    let mut host = ScrollerHost::new(app, starting_on_a_phone(), AT_START);
    assert_eq!(host.held_row(), Some(row()));
    host.set_lifecycle(Lifecycle::Foreground, LATER);

    let opened = host.lift_held_row(HELD, HELD_AT, LATER);

    assert_eq!(opened, None);
    assert_eq!(
        host.app().event_kinds()[1..],
        [HostEventKind::Lifecycle(Lifecycle::Foreground)]
    );
    assert_eq!(host.take_menu_to_open(LATER), Some(menu()));
}

#[test]
fn a_lifted_row_is_found_where_the_app_says_once_its_menu_closed_and_is_then_back() {
    let mut host = holding_a_row(vec![show_menu()]);
    host.lift_held_row(HELD, HELD_AT, LATER);

    host.menu_closed(None, LATER);
    assert_eq!(host.place_of_row_now(HELD, LATER), Some(ROW));
    host.lifted_row_back(LATER);

    assert_eq!(
        host.app().event_kinds()[2..],
        [
            HostEventKind::ServiceReply {
                id: RequestId(1),
                result: ServiceResult::MenuClosed { chosen: None },
            },
            HostEventKind::LiftedRowBack,
        ]
    );
}
