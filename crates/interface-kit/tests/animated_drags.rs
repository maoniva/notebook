use drawing::{Colour, DisplayItem, DisplayList};
use geometry::{Point, Rect, Size, Vector};
use host_contract::{App, Frame, HostEvent, HostEventKind, PointerPhase};
use interface_kit::{
    Animated, CoastTimes, DragAxis, DrawContext, Goal, GroupNumbers, KitApp, KitParts, Leaf,
    Motion, View, animated, animation, column, leaf, shown_when,
};
use reactive_values::{CheckSwitch, Reactive, Readable, derived, set_check_switch};

use crate::support::finger_event_of;
use crate::view_tree::{at, drawn_fills, frame_at, never_kept, sized, state};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Action {
    Hide,
    Released,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Model {
    shown: bool,
    releases: u8,
}

#[derive(Clone, Copy)]
struct Values {
    shown: Reactive<bool>,
    releases: Reactive<u8>,
}

fn make_values(model: &Model) -> Values {
    Values {
        shown: Reactive::new("box shown", model.shown),
        releases: Reactive::new("releases", model.releases),
    }
}

fn stamp_values(model: &Model, values: &Values) {
    values.shown.set(model.shown);
    values.releases.set(model.releases);
}

const fn apply(mut model: Model, action: Action) -> Model {
    match action {
        Action::Hide => model.shown = false,
        Action::Released => model.releases += 1,
    }
    model
}

const fn no_other_events(_: &Model, _: &HostEvent) -> Option<Action> {
    None
}

const STILL: Goal = Goal {
    place: 0.0,
    motion: Motion::Coast(CoastTimes {
        time_constant_millis: 300,
    }),
};

fn fill_box(context: &DrawContext, display_list: &mut DisplayList) {
    display_list.push(DisplayItem::FillRect {
        rect: Rect::new(Point::new(0.0, 0.0), context.size()),
        colour: Colour::opaque(10, 20, 30),
    });
}

fn offset_across(place: f64) -> GroupNumbers {
    GroupNumbers {
        offset: Vector::new(geometry::pixels_from_f64(place), 0.0),
        ..GroupNumbers::NONE
    }
}

fn dragged_box(_: ()) -> View<Action> {
    let place = animated("box place", Reactive::new("box goal", STILL), 0.1);
    animation(
        place,
        |place| offset_across(*place),
        column(()).style(sized(60.0, 40.0)).draw(fill_box),
    )
    .drag(place, DragAxis::X, |_| Action::Released)
}

fn draw_releases(releases: u8, _: &DrawContext, display_list: &mut DisplayList) {
    display_list.push(DisplayItem::FillRect {
        rect: Rect::new(Point::new(300.0, 0.0), Size::new(f32::from(releases), 1.0)),
        colour: Colour::opaque(200, 0, 0),
    });
}

fn hide_button(values: &Values) -> View<Action> {
    column(())
        .style(sized(20.0, 20.0))
        .on_press(Action::Hide)
        .draw_from(values.releases, |releases, context, display_list| {
            draw_releases(*releases, context, display_list);
        })
}

fn hide_button_and_box(values: &Values) -> View<Action> {
    column((
        hide_button(values),
        shown_when(values.shown, "dragged box", (), dragged_box),
    ))
}

fn started_app_of(root: fn(&Values) -> View<Action>) -> KitApp<Model, Values, Action> {
    set_check_switch(CheckSwitch::On);
    let mut app = crate::support::kit_app_offered_its_thread_s_working_time(KitParts {
        model: Model {
            shown: true,
            releases: 0,
        },
        make_values,
        stamp_values,
        root,
        apply,
        other_events: no_other_events,
        keeps_last_frame: never_kept,
    });
    app.handle_event(at(
        0,
        HostEventKind::Started(state(Size::new(400.0, 100.0), 1.0)),
    ));
    app.draw_frame(frame_at(0));
    app
}

fn finger(
    app: &mut KitApp<Model, Values, Action>,
    millis: u64,
    pointer_id: u64,
    phase: PointerPhase,
    point: Point,
) {
    app.handle_event(at(
        millis,
        HostEventKind::Pointer(finger_event_of(pointer_id, phase, point.x, point.y)),
    ));
}

fn rects_drawn(frame: &Frame) -> Vec<Rect> {
    drawn_fills(frame)
        .into_iter()
        .map(|(_, rect)| rect)
        .collect()
}

#[test]
fn a_drag_whose_view_goes_away_is_dropped_and_sends_no_release() {
    let mut app = started_app_of(hide_button_and_box);
    finger(&mut app, 10, 1, PointerPhase::Down, Point::new(10.0, 30.0));
    finger(&mut app, 20, 1, PointerPhase::Move, Point::new(40.0, 30.0));
    finger(&mut app, 30, 2, PointerPhase::Down, Point::new(10.0, 10.0));
    app.draw_frame(frame_at(40));

    finger(&mut app, 50, 1, PointerPhase::Move, Point::new(70.0, 30.0));
    finger(&mut app, 60, 1, PointerPhase::Up, Point::new(90.0, 30.0));
    let frame = app.draw_frame(frame_at(70));

    assert_eq!(
        rects_drawn(&frame),
        vec![Rect::new(Point::new(300.0, 0.0), Size::new(0.0, 1.0))]
    );
}

fn box_handle(place: Animated) -> View<Action> {
    column(())
        .style(sized(60.0, 40.0))
        .drag(place, DragAxis::X, |_| Action::Released)
}

fn box_beside_its_handle(values: &Values) -> View<Action> {
    let place = animated("box place", Reactive::new("box goal", STILL), 0.1);
    column((
        hide_button(values),
        animation(
            place,
            |place| offset_across(*place),
            column(()).style(sized(60.0, 40.0)).draw(fill_box),
        ),
        shown_when(values.shown, "box handle", place, box_handle),
    ))
}

#[test]
fn a_value_is_let_go_toward_its_goal_when_the_handle_that_held_it_goes_away() {
    let mut app = started_app_of(box_beside_its_handle);
    finger(&mut app, 10, 1, PointerPhase::Down, Point::new(10.0, 70.0));
    finger(&mut app, 20, 1, PointerPhase::Move, Point::new(40.0, 70.0));
    app.draw_frame(frame_at(30));
    finger(&mut app, 40, 2, PointerPhase::Down, Point::new(10.0, 10.0));
    app.draw_frame(frame_at(50));
    finger(&mut app, 60, 1, PointerPhase::Move, Point::new(70.0, 70.0));
    let frame = app.draw_frame(frame_at(10_000));

    assert_eq!(
        rects_drawn(&frame),
        vec![
            Rect::new(Point::new(300.0, 0.0), Size::new(0.0, 1.0)),
            Rect::new(Point::new(0.0, 20.0), Size::new(60.0, 40.0)),
        ]
    );
}

struct ModalLeaf;

impl Leaf<Action> for ModalLeaf {
    fn measure(&self) -> Size {
        Size::new(100.0, 40.0)
    }

    fn draw(&self, _: &DrawContext, _: &mut DisplayList) {}

    fn is_modal(&self) -> bool {
        true
    }
}

fn box_under_a_modal_overlay_once_hidden(values: &Values) -> View<Action> {
    let shown = values.shown;
    let covered = derived("box covered", move || !shown.get());
    column((hide_button(values), dragged_box(()))).overlay(covered, "modal overlay", (), |()| {
        leaf("modal leaf", ModalLeaf)
    })
}

#[test]
fn a_drag_whose_finger_lifts_under_a_modal_overlay_lets_its_value_go_and_sends_no_release() {
    let mut app = started_app_of(box_under_a_modal_overlay_once_hidden);
    finger(&mut app, 10, 1, PointerPhase::Down, Point::new(10.0, 30.0));
    finger(&mut app, 20, 1, PointerPhase::Move, Point::new(40.0, 30.0));
    finger(&mut app, 30, 2, PointerPhase::Down, Point::new(10.0, 10.0));
    app.draw_frame(frame_at(40));

    finger(&mut app, 50, 1, PointerPhase::Up, Point::new(40.0, 30.0));
    let frame = app.draw_frame(frame_at(10_000));

    assert_eq!(
        rects_drawn(&frame),
        vec![
            Rect::new(Point::new(300.0, 0.0), Size::new(0.0, 1.0)),
            Rect::new(Point::new(0.0, 20.0), Size::new(60.0, 40.0)),
        ]
    );
}
