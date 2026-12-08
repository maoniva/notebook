use std::cell::RefCell;

use geometry::{Point, Rect, Size};
use host_contract::{
    App, EventOutcome, HitKind, HostEvent, HostEventKind, HostTime, PointerButton, PointerEvent,
    PointerPhase,
};
use interface_kit::{
    ControlDescription, ControlDescriptions, ControlId, ControlStates, DescribesControls, KitApp,
    KitParts, Length, Placing, Role, Style, View, button, column,
};
use reactive_values::{Reactive, set_time_limit_clock};

use crate::support::mouse;
use crate::view_tree::{at, frame_at, never_kept, state, stopped_clock};

#[derive(Clone, Copy, Debug, PartialEq)]
enum FollowAction {
    Pointer(PointerPhase, Point),
    AnyPointer(PointerPhase, Point),
    Pressed,
}

thread_local! {
    static SENT: RefCell<Vec<FollowAction>> = const { RefCell::new(Vec::new()) };
}

#[derive(Clone, Copy)]
struct FollowValues {
    described: Reactive<ControlDescriptions>,
}

const fn followed(pointer: PointerEvent, _: HostTime) -> FollowAction {
    FollowAction::Pointer(pointer.phase, pointer.position)
}

const PAD: Style = Style {
    width: Length::Fixed(100.0),
    height: Length::Fixed(40.0),
    placing: Placing::At(Point::new(50.0, 50.0)),
    ..Style::COLUMN
};

const BUTTON_OVER_PAD: Style = Style {
    width: Length::Fixed(20.0),
    height: Length::Fixed(20.0),
    placing: Placing::At(Point::new(130.0, 50.0)),
    ..Style::COLUMN
};

fn pad_under_button(values: &FollowValues) -> View<FollowAction> {
    column(vec![
        column(())
            .named("pad")
            .style(PAD)
            .on_pointer(followed)
            .hit_kind(HitKind::Toolbar)
            .describe_from(values.described),
        button("Over")
            .named("over")
            .style(BUTTON_OVER_PAD)
            .on_press(FollowAction::Pressed),
    ])
}

const fn seen(pointer: PointerEvent, _: HostTime) -> FollowAction {
    FollowAction::AnyPointer(pointer.phase, pointer.position)
}

fn button_seeing_every_pointer(_: &FollowValues) -> View<FollowAction> {
    column(vec![
        button("Over")
            .named("over")
            .style(BUTTON_OVER_PAD)
            .on_press(FollowAction::Pressed),
    ])
    .on_any_pointer(seen)
}

fn pad_control() -> ControlDescription {
    ControlDescription {
        id: ControlId::new("pad control", 1),
        parent: None,
        role: Role::Button,
        label: "Pad".to_owned(),
        value: None,
        rect: Rect::new(Point::new(10.0, 10.0), Size::new(10.0, 10.0)),
        states: ControlStates::NONE,
        place_in_set: None,
        problem: None,
    }
}

fn following_app() -> KitApp<(), FollowValues, FollowAction> {
    app_with_root(pad_under_button)
}

fn app_with_root(
    root: fn(&FollowValues) -> View<FollowAction>,
) -> KitApp<(), FollowValues, FollowAction> {
    set_time_limit_clock(stopped_clock);
    SENT.with_borrow_mut(Vec::clear);
    let mut app = crate::support::kit_app_offered_its_thread_s_working_time(KitParts {
        model: (),
        make_values: |()| FollowValues {
            described: Reactive::new("pad described", {
                let mut described = ControlDescriptions::default();
                described.push(pad_control());
                described
            }),
        },
        stamp_values: |(), _| {},
        root,
        apply: |(), action| SENT.with_borrow_mut(|sent| sent.push(action)),
        other_events: |(), _: &HostEvent| None,
        keeps_last_frame: never_kept,
    });
    app.handle_event(at(
        0,
        HostEventKind::Started(state(Size::new(300.0, 200.0), 1.0)),
    ));
    app.draw_frame(frame_at(0));
    app
}

fn sent() -> Vec<FollowAction> {
    SENT.with_borrow(Clone::clone)
}

fn mouse_at(
    app: &mut KitApp<(), FollowValues, FollowAction>,
    millis: u64,
    phase: PointerPhase,
    x: f32,
    y: f32,
) -> EventOutcome {
    app.handle_event(at(millis, HostEventKind::Pointer(mouse(phase, x, y))))
}

#[test]
fn a_view_following_the_pointer_is_sent_its_moves_over_it_and_a_leave_once_it_moves_off() {
    let mut app = following_app();

    let over = mouse_at(&mut app, 10, PointerPhase::Move, 60.0, 60.0);
    let beside = mouse_at(&mut app, 20, PointerPhase::Move, 10.0, 10.0);
    mouse_at(&mut app, 30, PointerPhase::Move, 20.0, 10.0);

    assert_eq!(
        sent(),
        vec![
            FollowAction::Pointer(PointerPhase::Move, Point::new(60.0, 60.0)),
            FollowAction::Pointer(PointerPhase::Leave, Point::new(10.0, 10.0)),
        ]
    );
    assert_eq!(
        (over, beside),
        (EventOutcome::Ignored, EventOutcome::Ignored)
    );
}

#[test]
fn a_press_on_a_view_following_the_pointer_is_its_until_the_release_wherever_the_pointer_goes() {
    let mut app = following_app();

    let down = mouse_at(&mut app, 10, PointerPhase::Down, 60.0, 60.0);
    let away = mouse_at(&mut app, 20, PointerPhase::Move, 250.0, 150.0);
    let up = mouse_at(&mut app, 30, PointerPhase::Up, 250.0, 150.0);
    mouse_at(&mut app, 40, PointerPhase::Move, 260.0, 150.0);

    assert_eq!(
        sent(),
        vec![
            FollowAction::Pointer(PointerPhase::Down, Point::new(60.0, 60.0)),
            FollowAction::Pointer(PointerPhase::Move, Point::new(250.0, 150.0)),
            FollowAction::Pointer(PointerPhase::Up, Point::new(250.0, 150.0)),
        ]
    );
    assert_eq!(
        (down, away, up),
        (
            EventOutcome::Handled,
            EventOutcome::Handled,
            EventOutcome::Handled
        )
    );
}

#[test]
fn a_second_button_pressed_and_released_while_a_view_holds_the_pointer_leaves_it_held_until_the_first_lifts()
 {
    let mut app = following_app();
    let secondary = |phase| PointerEvent {
        button: Some(PointerButton::Secondary),
        ..mouse(phase, 250.0, 150.0)
    };

    mouse_at(&mut app, 10, PointerPhase::Down, 60.0, 60.0);
    app.handle_event(at(
        20,
        HostEventKind::Pointer(secondary(PointerPhase::Down)),
    ));
    app.handle_event(at(30, HostEventKind::Pointer(secondary(PointerPhase::Up))));
    let away = mouse_at(&mut app, 40, PointerPhase::Move, 260.0, 150.0);
    mouse_at(&mut app, 50, PointerPhase::Up, 260.0, 150.0);
    mouse_at(&mut app, 60, PointerPhase::Move, 270.0, 150.0);

    assert_eq!(
        sent(),
        vec![
            FollowAction::Pointer(PointerPhase::Down, Point::new(60.0, 60.0)),
            FollowAction::Pointer(PointerPhase::Down, Point::new(250.0, 150.0)),
            FollowAction::Pointer(PointerPhase::Up, Point::new(250.0, 150.0)),
            FollowAction::Pointer(PointerPhase::Move, Point::new(260.0, 150.0)),
            FollowAction::Pointer(PointerPhase::Up, Point::new(260.0, 150.0)),
        ]
    );
    assert_eq!(away, EventOutcome::Handled);
}

#[test]
fn a_view_over_one_following_the_pointer_takes_a_press_on_it_first() {
    let mut app = following_app();

    mouse_at(&mut app, 10, PointerPhase::Down, 140.0, 60.0);
    mouse_at(&mut app, 20, PointerPhase::Up, 140.0, 60.0);

    assert_eq!(sent(), vec![FollowAction::Pressed]);
    assert_eq!(app.hit_kind(Point::new(60.0, 60.0)), HitKind::Toolbar);
}

#[test]
fn a_view_describes_the_controls_a_property_gives_in_its_own_coordinates() {
    let app = following_app();

    assert_eq!(
        app.control_descriptions().as_slice(),
        [ControlDescription {
            rect: Rect::new(Point::new(60.0, 60.0), Size::new(10.0, 10.0)),
            ..pad_control()
        }]
    );
}

#[test]
fn the_root_is_sent_every_pointer_event_before_a_view_takes_it_taking_none_itself() {
    let mut app = app_with_root(button_seeing_every_pointer);

    let down = mouse_at(&mut app, 10, PointerPhase::Down, 140.0, 60.0);
    let up = mouse_at(&mut app, 20, PointerPhase::Up, 140.0, 60.0);
    let beside = mouse_at(&mut app, 30, PointerPhase::Move, 10.0, 10.0);

    assert_eq!(
        sent(),
        vec![
            FollowAction::AnyPointer(PointerPhase::Down, Point::new(140.0, 60.0)),
            FollowAction::Pressed,
            FollowAction::AnyPointer(PointerPhase::Up, Point::new(140.0, 60.0)),
            FollowAction::AnyPointer(PointerPhase::Move, Point::new(10.0, 10.0)),
        ]
    );
    assert_eq!(
        (down, up, beside),
        (
            EventOutcome::Handled,
            EventOutcome::Ignored,
            EventOutcome::Ignored
        )
    );
}
