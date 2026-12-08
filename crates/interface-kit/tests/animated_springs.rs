use drawing::{Colour, DisplayItem, DisplayList};
use geometry::{Point, Rect, Size};
use host_contract::{App, Frame, HostEvent, HostEventKind, HostRequest, PointerPhase};
use interface_kit::{
    DrawContext, Ease, Easing, Goal, KitApp, KitParts, Motion, Spring, SpringTimes, View, animated,
    column,
};
use reactive_values::{CheckSwitch, Reactive, set_check_switch};

use crate::support::mouse;
use crate::view_tree::{at, drawn_fills, frame_at, never_kept, sized, state};

#[derive(Clone, Copy, Debug, PartialEq)]
struct Model {
    goal: Goal,
    rests_within: f64,
}

#[derive(Clone, Copy)]
struct Values {
    goal: Reactive<Goal>,
    rests_within: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Move;

fn make_values(model: &Model) -> Values {
    Values {
        goal: Reactive::new("goal", model.goal),
        rests_within: model.rests_within,
    }
}

fn stamp_values(model: &Model, values: &Values) {
    values.goal.set(model.goal);
}

const fn apply(mut model: Model, _: Move) -> Model {
    model.goal.place = 100.0;
    model
}

const fn no_other_events(_: &Model, _: &HostEvent) -> Option<Move> {
    None
}

fn draw_at_place(place: f64, _: &DrawContext, display_list: &mut DisplayList) {
    display_list.push(DisplayItem::FillRect {
        rect: Rect::new(
            Point::new(geometry::pixels_from_f64(place), 20.0),
            Size::new(1.0, 1.0),
        ),
        colour: Colour::opaque(10, 20, 30),
    });
}

fn moving_mark(values: &Values) -> View<Move> {
    let place = animated("place", values.goal, values.rests_within);
    column((
        column(()).style(sized(10.0, 10.0)).on_press(Move),
        column(())
            .style(sized(200.0, 30.0))
            .draw_from(place, |place, context, display_list| {
                draw_at_place(*place, context, display_list);
            }),
    ))
}

fn moved_on(damping_percent: u8, rests_within: f64) -> KitApp<Model, Values, Move> {
    let motion = Motion::Spring(SpringTimes {
        response_millis: 400,
        damping_percent,
    });
    moved_by(motion, rests_within)
}

fn moved_by(motion: Motion, rests_within: f64) -> KitApp<Model, Values, Move> {
    set_check_switch(CheckSwitch::On);
    let mut app = crate::support::kit_app_offered_its_thread_s_working_time(KitParts {
        model: Model {
            goal: Goal { place: 0.0, motion },
            rests_within,
        },
        make_values,
        stamp_values,
        root: moving_mark,
        apply,
        other_events: no_other_events,
        keeps_last_frame: never_kept,
    });
    app.handle_event(at(
        0,
        HostEventKind::Started(state(Size::new(300.0, 100.0), 1.0)),
    ));
    app.draw_frame(frame_at(0));
    app.handle_event(at(
        0,
        HostEventKind::Pointer(mouse(PointerPhase::Down, 5.0, 5.0)),
    ));
    app.draw_frame(frame_at(0));
    app
}

fn mark_place(frame: &Frame) -> f32 {
    let (_, mark) = drawn_fills(frame)[0];
    (mark.origin.x * 100.0).round() / 100.0
}

fn places_at(app: &mut KitApp<Model, Values, Move>, times: &[u64]) -> Vec<f32> {
    times
        .iter()
        .map(|millis| mark_place(&app.draw_frame(frame_at(*millis))))
        .collect()
}

fn place_at_rest(app: &mut KitApp<Model, Values, Move>, millis: u64) -> Option<f32> {
    let mut requests = Vec::new();
    app.drain_requests(&mut requests);
    let place = mark_place(&app.draw_frame(frame_at(millis)));
    requests.clear();
    app.drain_requests(&mut requests);
    (!requests.contains(&HostRequest::Frame)).then_some(place)
}

#[test]
fn a_spring_damped_just_enough_not_to_overshoot_moves_without_swinging_and_comes_to_rest() {
    let mut app = moved_on(100, 0.01);

    assert_eq!(
        places_at(&mut app, &[100, 200, 300]),
        vec![46.56, 82.1, 94.87]
    );
    assert_eq!(place_at_rest(&mut app, 5000), Some(100.0));
}

#[test]
fn a_spring_damped_past_that_creeps_to_its_goal_and_comes_to_rest() {
    let mut app = moved_on(150, 0.01);

    assert_eq!(
        places_at(&mut app, &[100, 200, 300]),
        vec![36.02, 64.74, 80.65]
    );
    assert_eq!(place_at_rest(&mut app, 5000), Some(100.0));
}

#[test]
fn an_undamped_spring_swings_for_a_minute_and_then_rests_at_its_goal() {
    let mut app = moved_on(0, 0.01);

    assert_eq!(places_at(&mut app, &[200, 400]), vec![200.0, 0.0]);
    assert_eq!(places_at(&mut app, &[59_800]), vec![200.0]);
    assert_eq!(place_at_rest(&mut app, 60_000), Some(100.0));
}

#[test]
fn a_spring_that_rests_within_no_distance_comes_to_rest_all_the_same() {
    let mut app = moved_on(100, 0.0);

    assert_eq!(places_at(&mut app, &[100]), vec![46.56]);
    assert_eq!(place_at_rest(&mut app, 60_000), Some(100.0));
}

#[test]
fn a_paced_move_takes_its_time_for_each_unit_of_distance_and_then_rests() {
    let mut app = moved_by(
        Motion::Paced(Ease {
            millis: 2,
            easing: Easing::Linear,
        }),
        1e-6,
    );

    assert_eq!(places_at(&mut app, &[50, 100, 150]), vec![25.0, 50.0, 75.0]);
    assert_eq!(place_at_rest(&mut app, 200), Some(100.0));
}

#[test]
fn a_spring_from_rest_starts_still_overshoots_and_is_cut_off_at_its_goal_at_its_settle_time() {
    let mut app = moved_by(
        Motion::SpringFromRest(Spring {
            response_millis: 192,
            damping_percent: 85,
            settle_millis: 266,
        }),
        1e-6,
    );

    assert_eq!(
        places_at(&mut app, &[30, 60, 200]),
        vec![27.64, 64.23, 100.55]
    );
    assert_eq!(place_at_rest(&mut app, 266), Some(100.0));
}
