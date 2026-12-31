use geometry::{Point, Size};
use host_contract::{App, HeldRows, HostEventKind, HostState, PointerPhase, ScrollerName};
use interface_kit::{
    ControlSizes, DragDirection, Gesture, KitApp, KitParts, Length, ListLook, ListRows, Picture,
    RowSwipe, Style, View, column, list,
};
use reactive_values::{Reactive, set_time_limit_clock};

use crate::support::{finger_event_of, kit_app_offered_its_thread_s_working_time};
use crate::view_tree::{at, frame_at, never_kept, state, stopped_clock};

const APP_AREA: Size = Size::new(200.0, 300.0);
const ON_THE_FIRST_ROW: Point = Point::new(60.0, 30.0);

#[derive(Clone, Copy, Debug, PartialEq)]
enum Sent {
    RowPressed(u64),
    RowMenuWanted(u64),
    RowSwiped(u64),
    DraggedAround,
    HeldAround,
    TappedAround,
}

type RowsApp = KitApp<Vec<Sent>, Reactive<Vec<u64>>, Sent>;

const FILLS: Style = Style {
    width: Length::Fill,
    height: Length::Fill,
    ..Style::COLUMN
};

fn rows_in_a_view_with_gestures(rows: &Reactive<Vec<u64>>) -> View<Sent> {
    let rows = list(
        "rows",
        *rows,
        ListRows {
            key_of: |key: &u64| *key,
            props: (),
            set_up: |_, _, ()| column(()),
            on_press: Some(Sent::RowPressed),
            on_menu: Some(|key, _| Sent::RowMenuWanted(key)),
        },
        ListLook {
            scroller: ScrollerName("rows"),
            room_above: 0.0,
            room_below: 0.0,
            sizes: ControlSizes::FINGER,
        },
    )
    .style(FILLS)
    .row_swipe(
        RowSwipe {
            label: "Swipe",
            picture: Picture { steps: &[] },
            action: Sent::RowSwiped,
        },
        true,
    );
    column((rows,))
        .named("around")
        .style(FILLS)
        .gesture(Gesture::drag(&[DragDirection::Right], |_| {
            Sent::DraggedAround
        }))
        .gesture(Gesture::hold(Sent::HeldAround))
        .gesture(Gesture::tap(Sent::TappedAround))
}

fn with_a_finger_on_the_first_row(host_state: HostState) -> RowsApp {
    set_time_limit_clock(stopped_clock);
    let mut app = kit_app_offered_its_thread_s_working_time(KitParts {
        model: Vec::new(),
        make_values: |_: &Vec<Sent>| Reactive::new("rows", vec![7, 8]),
        stamp_values: |_, _| {},
        root: rows_in_a_view_with_gestures,
        apply: |mut model, sent| {
            model.push(sent);
            model
        },
        other_events: |_, _| None,
        keeps_last_frame: never_kept,
    });
    app.handle_event(at(0, HostEventKind::Started(host_state)));
    app.draw_frame(frame_at(0));
    app.keep_actions_applied();
    finger(&mut app, 0, PointerPhase::Down, ON_THE_FIRST_ROW);
    app
}

fn finger(app: &mut RowsApp, millis: u64, phase: PointerPhase, at_point: Point) {
    let finger = finger_event_of(1, phase, at_point.x, at_point.y);
    app.handle_event(at(millis, HostEventKind::Pointer(finger)));
}

fn actions(app: &mut RowsApp, millis: u64) -> Vec<String> {
    app.draw_frame(frame_at(millis));
    app.actions_applied().to_vec()
}

fn winner(app: &RowsApp) -> Option<String> {
    app.last_touch()?.winner
}

#[test]
fn a_row_s_swipe_wins_over_a_drag_the_same_way_declared_around_the_list() {
    let mut app = with_a_finger_on_the_first_row(state(APP_AREA, 1.0));

    finger(&mut app, 10, PointerPhase::Move, Point::new(71.0, 30.0));
    assert_eq!(winner(&app).as_deref(), Some("rows swipe"));
    finger(&mut app, 20, PointerPhase::Move, Point::new(180.0, 30.0));
    finger(&mut app, 30, PointerPhase::Up, Point::new(180.0, 30.0));

    assert_eq!(actions(&mut app, 40), ["app: RowSwiped(7)"]);
}

#[test]
fn a_rest_on_a_row_opens_its_menu_and_is_no_hold_of_the_view_around_the_list() {
    let mut app = with_a_finger_on_the_first_row(state(APP_AREA, 1.0));

    app.handle_event(at(500, HostEventKind::Wake));
    app.handle_event(at(700, HostEventKind::Wake));

    assert_eq!(winner(&app).as_deref(), Some("rows hold"));
    assert_eq!(actions(&mut app, 710), ["app: RowMenuWanted(7)"]);
}

#[test]
fn a_row_the_platform_lifts_is_no_hold_of_the_view_around_the_list() {
    let mut host_state = state(APP_AREA, 1.0);
    host_state.abilities.held_rows = HeldRows::LiftedByPlatform;
    let mut app = with_a_finger_on_the_first_row(host_state);
    let id = app.held_row().expect("a finger rests on a row").id;

    let lifted = HostEventKind::HeldRowLifted {
        id,
        at: ON_THE_FIRST_ROW,
    };
    app.handle_event(at(500, lifted));
    app.handle_event(at(700, HostEventKind::Wake));

    assert_eq!(actions(&mut app, 710), ["app: RowMenuWanted(7)"]);
}

#[test]
fn a_tap_on_a_row_is_the_row_s_alone() {
    let mut app = with_a_finger_on_the_first_row(state(APP_AREA, 1.0));

    finger(&mut app, 100, PointerPhase::Up, ON_THE_FIRST_ROW);

    assert_eq!(actions(&mut app, 110), ["app: RowPressed(7)"]);
}
