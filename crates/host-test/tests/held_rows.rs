use std::time::Duration;

use drawing::DisplayList;
use geometry::{Point, Rect, Size};
use host_contract::{
    HeldRow, HeldRowId, HeldRows, HostEventKind, HostRequest, HostState, MenuAnchor, Menus,
    Modifiers, PlatformMenu, PointerEvent, PointerId, PointerKind, PointerPhase, RequestId,
    ServiceRequest, ServiceResult,
};
use host_test::{TestHost, ios_state};

use crate::recording_app::RecordingApp;

const HELD: HeldRowId = HeldRowId { list: 3, row: 7 };
const HELD_AT: Point = Point::new(30.0, 40.0);

fn lifting_held_rows() -> HostState {
    let mut state = ios_state(Size::new(400.0, 800.0));
    state.abilities.menus = Menus::PlatformWithButtonRows;
    state.abilities.held_rows = HeldRows::LiftedByPlatform;
    state
}

const fn finger(phase: PointerPhase) -> PointerEvent {
    PointerEvent {
        pointer: PointerId(1),
        kind: PointerKind::Finger,
        phase,
        position: HELD_AT,
        button: None,
        modifiers: Modifiers::NONE,
        told_late_by: Duration::ZERO,
    }
}

fn show_menu(id: u64) -> HostRequest {
    HostRequest::Service {
        id: RequestId(id),
        service: ServiceRequest::ShowMenu(PlatformMenu {
            label: "Monday".to_owned(),
            entries: Vec::new(),
            anchor: MenuAnchor::Point(HELD_AT),
        }),
    }
}

fn answering_a_lift(answers: Vec<HostRequest>) -> RecordingApp {
    RecordingApp::responding(move |kind| match kind {
        HostEventKind::HeldRowLifted { .. } => answers.clone(),
        _ => Vec::new(),
    })
}

fn with_a_held_row(answers_to_the_lift: Vec<HostRequest>) -> TestHost<RecordingApp> {
    let mut app = answering_a_lift(answers_to_the_lift);
    app.held_row = Some(HeldRow {
        id: HELD,
        rect: Rect::new(Point::new(12.0, 20.0), Size::new(376.0, 64.0)),
        corner_radius: 16.0,
        display_list: DisplayList::new(),
    });
    TestHost::new(app, lifting_held_rows())
}

fn lifts_and_returns(host: &TestHost<RecordingApp>) -> Vec<HostEventKind> {
    host.app()
        .event_kinds()
        .into_iter()
        .filter(|kind| {
            matches!(
                kind,
                HostEventKind::HeldRowLifted { .. }
                    | HostEventKind::LiftedRowBack
                    | HostEventKind::ServiceReply { .. }
            )
        })
        .collect()
}

const LIFTED: HostEventKind = HostEventKind::HeldRowLifted {
    id: HELD,
    at: HELD_AT,
};

#[test]
fn a_row_a_finger_stays_on_for_half_a_second_is_lifted_until_its_menu_closes() {
    let mut host = with_a_held_row(vec![show_menu(1)]);
    host.send_pointer(finger(PointerPhase::Down));

    host.advance_time(Duration::from_millis(499));
    assert_eq!(lifts_and_returns(&host), []);
    host.advance_time(Duration::from_millis(1));
    assert_eq!(lifts_and_returns(&host), [LIFTED]);
    host.send_pointer(finger(PointerPhase::Up));
    host.close_platform_menu();

    assert_eq!(
        lifts_and_returns(&host),
        [
            LIFTED,
            HostEventKind::ServiceReply {
                id: RequestId(1),
                result: ServiceResult::MenuClosed { chosen: None },
            },
            HostEventKind::LiftedRowBack,
        ]
    );
}

#[test]
fn a_row_whose_menu_the_app_does_not_ask_for_goes_back_at_once() {
    let mut host = with_a_held_row(Vec::new());
    host.send_pointer(finger(PointerPhase::Down));

    host.advance_time(Duration::from_secs(2));

    assert_eq!(
        lifts_and_returns(&host),
        [LIFTED, HostEventKind::LiftedRowBack]
    );
}

#[test]
fn a_finger_that_lifts_or_whose_row_is_no_longer_held_lifts_no_row() {
    let mut released = with_a_held_row(vec![show_menu(1)]);
    released.send_pointer(finger(PointerPhase::Down));
    released.advance_time(Duration::from_millis(300));
    released.send_pointer(finger(PointerPhase::Up));
    released.advance_time(Duration::from_secs(1));

    let mut on_no_row = TestHost::new(answering_a_lift(vec![show_menu(1)]), lifting_held_rows());
    on_no_row.send_pointer(finger(PointerPhase::Down));
    on_no_row.advance_time(Duration::from_secs(1));

    assert_eq!(lifts_and_returns(&released), []);
    assert_eq!(lifts_and_returns(&on_no_row), []);
}
