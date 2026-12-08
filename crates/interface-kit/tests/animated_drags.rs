use drawing::{Colour, DisplayItem, DisplayList};
use geometry::{Point, Rect, Size, Vector};
use host_contract::{
    App, HostEvent, HostEventKind, PointerButton, PointerEvent, PointerId, PointerKind,
    PointerPhase,
};
use interface_kit::{
    CoastTimes, DragAxis, DrawContext, Goal, GroupNumbers, KitParts, Motion, View, animated,
    animation, column, shown_when,
};
use reactive_values::{CheckSwitch, Reactive, set_check_switch};

use crate::support::pointer;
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

fn hide_button_and_box(values: &Values) -> View<Action> {
    column((
        column(())
            .style(sized(20.0, 20.0))
            .on_press(Action::Hide)
            .draw_from(values.releases, |releases, context, display_list| {
                draw_releases(*releases, context, display_list);
            }),
        shown_when(values.shown, "dragged box", (), dragged_box),
    ))
}

fn finger(id: u64, phase: PointerPhase, x: f32, y: f32) -> PointerEvent {
    PointerEvent {
        pointer: PointerId(id),
        button: matches!(phase, PointerPhase::Down | PointerPhase::Up)
            .then_some(PointerButton::Primary),
        ..pointer(PointerKind::Finger, phase, x, y)
    }
}

#[test]
fn a_drag_whose_view_goes_away_is_dropped_and_sends_no_release() {
    set_check_switch(CheckSwitch::On);
    let mut app = crate::support::kit_app_offered_its_thread_s_working_time(KitParts {
        model: Model {
            shown: true,
            releases: 0,
        },
        make_values,
        stamp_values,
        root: hide_button_and_box,
        apply,
        other_events: no_other_events,
        keeps_last_frame: never_kept,
    });
    app.handle_event(at(
        0,
        HostEventKind::Started(state(Size::new(400.0, 100.0), 1.0)),
    ));
    app.draw_frame(frame_at(0));
    app.handle_event(at(
        10,
        HostEventKind::Pointer(finger(1, PointerPhase::Down, 10.0, 30.0)),
    ));
    app.handle_event(at(
        20,
        HostEventKind::Pointer(finger(1, PointerPhase::Move, 40.0, 30.0)),
    ));
    app.handle_event(at(
        30,
        HostEventKind::Pointer(finger(2, PointerPhase::Down, 10.0, 10.0)),
    ));
    app.draw_frame(frame_at(40));

    app.handle_event(at(
        50,
        HostEventKind::Pointer(finger(1, PointerPhase::Move, 70.0, 30.0)),
    ));
    app.handle_event(at(
        60,
        HostEventKind::Pointer(finger(1, PointerPhase::Up, 90.0, 30.0)),
    ));
    let frame = app.draw_frame(frame_at(70));

    assert_eq!(
        drawn_fills(&frame)
            .into_iter()
            .map(|(_, rect)| rect)
            .collect::<Vec<_>>(),
        vec![Rect::new(Point::new(300.0, 0.0), Size::new(0.0, 1.0))]
    );
}
