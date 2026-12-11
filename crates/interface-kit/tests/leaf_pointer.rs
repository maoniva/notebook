use std::cell::{Cell, RefCell};

use drawing::DisplayList;
use geometry::{Point, Size};
use host_contract::{
    App, EventOutcome, HitKind, HostEventKind, HostTime, PointerButton, PointerEvent, PointerId,
    PointerPhase,
};
use interface_kit::{
    CoastTimes, DragAxis, DrawContext, Goal, GroupNumbers, KitApp, Leaf, LeafContext, Motion,
    Placing, Style, View, animated, animation, column, leaf,
};
use reactive_values::Reactive;

use crate::support::{finger_event_of, mouse, mouse_at};
use crate::view_tree::{Action, Model, Values, at, sized, started_app};

thread_local! {
    static POINTER_SEEN: RefCell<Vec<(PointerPhase, Point)>> = const { RefCell::new(Vec::new()) };
    static PRESS_USED: Cell<bool> = const { Cell::new(true) };
}

struct PointerTakingLeaf;

impl Leaf<Action> for PointerTakingLeaf {
    fn measure(&self) -> Size {
        Size::new(100.0, 60.0)
    }

    fn draw(&self, _: &DrawContext, _: &mut DisplayList) {}

    fn takes_pointer(&self) -> bool {
        true
    }

    fn pointer(
        &self,
        pointer: &PointerEvent,
        _: HostTime,
        _: &mut LeafContext<'_, Action>,
    ) -> EventOutcome {
        POINTER_SEEN.with_borrow_mut(|seen| seen.push((pointer.phase, pointer.position)));
        if PRESS_USED.get() {
            EventOutcome::Handled
        } else {
            EventOutcome::Ignored
        }
    }
}

struct FocusTakingLeaf;

impl Leaf<Action> for FocusTakingLeaf {
    fn measure(&self) -> Size {
        Size::new(100.0, 60.0)
    }

    fn draw(&self, _: &DrawContext, _: &mut DisplayList) {}

    fn takes_focus(&self) -> bool {
        true
    }

    fn pointer(
        &self,
        pointer: &PointerEvent,
        _: HostTime,
        _: &mut LeafContext<'_, Action>,
    ) -> EventOutcome {
        POINTER_SEEN.with_borrow_mut(|seen| seen.push((pointer.phase, pointer.position)));
        EventOutcome::Handled
    }
}

fn focus_taker(_: &Values) -> View<Action> {
    column((leaf("focus taker", FocusTakingLeaf),)).named("root")
}

const STILL: Goal = Goal {
    place: 0.0,
    motion: Motion::Coast(CoastTimes {
        time_constant_millis: 300,
    }),
};

fn pointer_taker_under_a_dragged_view(_: &Values) -> View<Action> {
    let place = animated("dragged place", Reactive::new("dragged goal", STILL), 0.1);
    column((
        leaf("pointer taker", PointerTakingLeaf),
        animation(
            place,
            |_| GroupNumbers::NONE,
            column(()).named("dragged view").style(sized(40.0, 20.0)),
        )
        .style(Style {
            placing: Placing::At(Point::new(0.0, 0.0)),
            ..sized(40.0, 20.0)
        })
        .drag(place, DragAxis::X, |_| Action::PressedOuter),
    ))
    .named("root")
}

fn pointer_taker_under_a_spacer(_: &Values) -> View<Action> {
    column((
        column(()).named("spacer").style(sized(100.0, 40.0)),
        leaf("pointer taker", PointerTakingLeaf),
    ))
    .named("root")
}

fn pointer_taker_under_a_pressable_view(_: &Values) -> View<Action> {
    column((
        leaf("pointer taker", PointerTakingLeaf),
        column(())
            .named("pressable view")
            .style(Style {
                placing: Placing::At(Point::new(0.0, 0.0)),
                ..sized(40.0, 20.0)
            })
            .on_press(Action::PressedOuter),
    ))
    .named("root")
}

fn pointer_taker_under_a_bare_view(_: &Values) -> View<Action> {
    column((
        leaf("pointer taker", PointerTakingLeaf),
        column(())
            .named("bare view")
            .style(Style {
                placing: Placing::At(Point::new(0.0, 0.0)),
                ..sized(40.0, 20.0)
            })
            .hit_kind(HitKind::Control),
    ))
    .named("root")
}

fn pointer_taker_under_a_button_with_a_gap(_: &Values) -> View<Action> {
    column((
        leaf("pointer taker", PointerTakingLeaf),
        column((
            column(())
                .named("pressable view")
                .style(sized(80.0, 40.0))
                .on_press(Action::PressedOuter),
            column(())
                .named("gap")
                .style(Style {
                    placing: Placing::At(Point::new(0.0, 0.0)),
                    ..sized(30.0, 40.0)
                })
                .hit_kind(HitKind::Background),
        ))
        .style(Style {
            placing: Placing::At(Point::new(0.0, 0.0)),
            ..sized(80.0, 40.0)
        }),
    ))
    .named("root")
}

const fn followed(_: PointerEvent, _: HostTime) -> Action {
    Action::PressedOuter
}

fn pointer_taker_under_a_view_following_the_pointer(_: &Values) -> View<Action> {
    column((
        leaf("pointer taker", PointerTakingLeaf),
        column(())
            .named("following view")
            .style(Style {
                placing: Placing::At(Point::new(0.0, 0.0)),
                ..sized(40.0, 20.0)
            })
            .hit_kind(HitKind::Toolbar)
            .on_pointer(followed),
    ))
    .named("root")
}

fn started() -> KitApp<Model, Values, Action> {
    started_with(pointer_taker_under_a_spacer)
}

fn started_with(root: fn(&Values) -> View<Action>) -> KitApp<Model, Values, Action> {
    POINTER_SEEN.with_borrow_mut(Vec::clear);
    PRESS_USED.set(true);
    started_app(root, Size::new(300.0, 200.0), 1.0)
}

fn secondary_mouse_at(
    app: &mut KitApp<Model, Values, Action>,
    millis: u64,
    phase: PointerPhase,
    x: f32,
    y: f32,
) -> EventOutcome {
    let mut secondary = mouse(phase, x, y);
    secondary.button = Some(PointerButton::Secondary);
    app.handle_event(at(millis, HostEventKind::Pointer(secondary)))
}

fn finger_at(app: &mut KitApp<Model, Values, Action>, millis: u64, finger: PointerEvent) {
    app.handle_event(at(millis, HostEventKind::Pointer(finger)));
}

fn pointer_seen() -> Vec<(PointerPhase, Point)> {
    POINTER_SEEN.with_borrow(Clone::clone)
}

#[test]
fn a_leaf_that_takes_the_pointer_gets_a_press_on_it_and_every_move_until_the_release_wherever_it_lies()
 {
    let mut app = started();

    let pressed = mouse_at(&mut app, 10, PointerPhase::Down, 20.0, 50.0);
    mouse_at(&mut app, 20, PointerPhase::Move, 250.0, 150.0);
    mouse_at(&mut app, 30, PointerPhase::Up, 250.0, 150.0);

    assert_eq!(pressed, EventOutcome::Handled);
    assert_eq!(
        pointer_seen(),
        vec![
            (PointerPhase::Down, Point::new(20.0, 10.0)),
            (PointerPhase::Move, Point::new(250.0, 110.0)),
            (PointerPhase::Up, Point::new(250.0, 110.0)),
        ]
    );
}

#[test]
fn a_leaf_that_takes_the_pointer_gets_no_press_beside_it() {
    let mut app = started();

    mouse_at(&mut app, 10, PointerPhase::Down, 20.0, 20.0);
    mouse_at(&mut app, 20, PointerPhase::Up, 20.0, 20.0);

    assert_eq!(pointer_seen(), Vec::new());
}

#[test]
fn a_secondary_press_on_a_leaf_that_takes_the_pointer_reaches_it_and_its_release_does_not() {
    let mut app = started();

    let pressed = secondary_mouse_at(&mut app, 10, PointerPhase::Down, 20.0, 50.0);
    secondary_mouse_at(&mut app, 20, PointerPhase::Up, 20.0, 50.0);
    mouse_at(&mut app, 30, PointerPhase::Move, 250.0, 150.0);

    assert_eq!(pressed, EventOutcome::Handled);
    assert_eq!(
        pointer_seen(),
        vec![(PointerPhase::Down, Point::new(20.0, 10.0))]
    );
}

#[test]
fn a_secondary_press_that_a_leaf_that_takes_the_pointer_does_not_use_is_not_taken() {
    let mut app = started();
    PRESS_USED.set(false);

    let pressed = secondary_mouse_at(&mut app, 10, PointerPhase::Down, 20.0, 50.0);

    assert_eq!(pressed, EventOutcome::Ignored);
    assert_eq!(
        pointer_seen(),
        vec![(PointerPhase::Down, Point::new(20.0, 10.0))]
    );
}

#[test]
fn a_secondary_press_beside_a_leaf_that_takes_the_pointer_does_not_reach_it() {
    let mut app = started();

    secondary_mouse_at(&mut app, 10, PointerPhase::Down, 20.0, 20.0);

    assert_eq!(pointer_seen(), Vec::new());
}

#[test]
fn a_secondary_press_on_a_view_over_a_leaf_that_takes_the_pointer_does_not_reach_the_leaf() {
    let mut app = started_with(pointer_taker_under_a_pressable_view);

    secondary_mouse_at(&mut app, 10, PointerPhase::Down, 10.0, 10.0);

    assert_eq!(pointer_seen(), Vec::new());
}

#[test]
fn a_press_that_a_leaf_that_takes_the_pointer_does_not_use_is_not_taken() {
    let mut app = started();
    PRESS_USED.set(false);

    let pressed = mouse_at(&mut app, 10, PointerPhase::Down, 20.0, 50.0);
    mouse_at(&mut app, 20, PointerPhase::Move, 250.0, 150.0);

    assert_eq!(pressed, EventOutcome::Ignored);
    assert_eq!(
        pointer_seen(),
        vec![(PointerPhase::Down, Point::new(20.0, 10.0))]
    );
}

#[test]
fn a_leaf_holding_the_pointer_gets_no_other_buttons_events_until_the_primary_release() {
    let mut app = started();

    mouse_at(&mut app, 10, PointerPhase::Down, 20.0, 50.0);
    secondary_mouse_at(&mut app, 20, PointerPhase::Down, 30.0, 50.0);
    secondary_mouse_at(&mut app, 30, PointerPhase::Up, 30.0, 50.0);
    mouse_at(&mut app, 40, PointerPhase::Move, 250.0, 150.0);
    mouse_at(&mut app, 50, PointerPhase::Up, 250.0, 150.0);

    assert_eq!(
        pointer_seen(),
        vec![
            (PointerPhase::Down, Point::new(20.0, 10.0)),
            (PointerPhase::Move, Point::new(250.0, 110.0)),
            (PointerPhase::Up, Point::new(250.0, 110.0)),
        ]
    );
}

#[test]
fn a_press_on_a_view_over_a_leaf_that_takes_the_pointer_goes_to_the_view() {
    let mut app = started_with(pointer_taker_under_a_pressable_view);

    let pressed = mouse_at(&mut app, 10, PointerPhase::Down, 10.0, 10.0);
    mouse_at(&mut app, 20, PointerPhase::Up, 10.0, 10.0);

    assert_eq!(pressed, EventOutcome::Handled);
    assert_eq!(pointer_seen(), Vec::new());
}

#[test]
fn a_secondary_press_on_a_leaf_that_takes_the_pointer_while_a_view_holds_a_press_does_not_reach_it()
{
    let mut app = started_with(pointer_taker_under_a_pressable_view);

    mouse_at(&mut app, 10, PointerPhase::Down, 10.0, 10.0);
    let pressed = secondary_mouse_at(&mut app, 20, PointerPhase::Down, 80.0, 40.0);
    secondary_mouse_at(&mut app, 30, PointerPhase::Up, 80.0, 40.0);

    assert_eq!(pressed, EventOutcome::Ignored);
    assert_eq!(pointer_seen(), Vec::new());
}

#[test]
fn a_cancel_ends_a_leaf_s_hold_of_the_pointer() {
    let mut app = started();

    mouse_at(&mut app, 10, PointerPhase::Down, 20.0, 50.0);
    mouse_at(&mut app, 20, PointerPhase::Cancel, 20.0, 50.0);
    mouse_at(&mut app, 30, PointerPhase::Move, 250.0, 150.0);

    assert_eq!(
        pointer_seen(),
        vec![
            (PointerPhase::Down, Point::new(20.0, 10.0)),
            (PointerPhase::Cancel, Point::new(20.0, 10.0)),
        ]
    );
}

#[test]
fn a_secondary_press_on_a_leaf_that_takes_the_focus_but_not_the_pointer_does_not_reach_it() {
    let mut app = started_with(focus_taker);

    secondary_mouse_at(&mut app, 10, PointerPhase::Down, 20.0, 20.0);
    secondary_mouse_at(&mut app, 20, PointerPhase::Up, 20.0, 20.0);

    assert_eq!(pointer_seen(), Vec::new());
}

#[test]
fn a_secondary_press_on_a_leaf_that_takes_the_pointer_during_a_views_drag_stays_with_the_drag() {
    let mut app = started_with(pointer_taker_under_a_dragged_view);

    mouse_at(&mut app, 10, PointerPhase::Down, 10.0, 10.0);
    mouse_at(&mut app, 20, PointerPhase::Move, 30.0, 10.0);
    let pressed = secondary_mouse_at(&mut app, 30, PointerPhase::Down, 80.0, 40.0);
    secondary_mouse_at(&mut app, 40, PointerPhase::Up, 80.0, 40.0);

    assert_eq!(pressed, EventOutcome::Handled);
    assert_eq!(pointer_seen(), Vec::new());
}

#[test]
fn another_finger_s_press_on_a_leaf_holding_a_finger_takes_the_hold_with_no_cancel() {
    let mut app = started();

    finger_at(
        &mut app,
        10,
        finger_event_of(1, PointerPhase::Down, 20.0, 50.0),
    );
    finger_at(
        &mut app,
        20,
        finger_event_of(2, PointerPhase::Down, 60.0, 50.0),
    );
    finger_at(
        &mut app,
        30,
        finger_event_of(1, PointerPhase::Move, 30.0, 50.0),
    );
    finger_at(
        &mut app,
        40,
        finger_event_of(1, PointerPhase::Up, 30.0, 50.0),
    );
    finger_at(
        &mut app,
        50,
        finger_event_of(2, PointerPhase::Move, 70.0, 50.0),
    );
    finger_at(
        &mut app,
        60,
        finger_event_of(2, PointerPhase::Up, 70.0, 50.0),
    );

    assert_eq!(
        pointer_seen(),
        vec![
            (PointerPhase::Down, Point::new(20.0, 10.0)),
            (PointerPhase::Down, Point::new(60.0, 10.0)),
            (PointerPhase::Move, Point::new(70.0, 10.0)),
            (PointerPhase::Up, Point::new(70.0, 10.0)),
        ]
    );
}

#[test]
fn another_finger_s_press_on_a_view_cancels_a_leaf_s_hold_of_a_finger() {
    let mut app = started_with(pointer_taker_under_a_pressable_view);

    finger_at(
        &mut app,
        10,
        finger_event_of(1, PointerPhase::Down, 60.0, 40.0),
    );
    finger_at(
        &mut app,
        20,
        finger_event_of(1, PointerPhase::Move, 70.0, 40.0),
    );
    finger_at(
        &mut app,
        30,
        finger_event_of(2, PointerPhase::Down, 10.0, 10.0),
    );
    finger_at(
        &mut app,
        40,
        finger_event_of(1, PointerPhase::Move, 80.0, 40.0),
    );
    finger_at(
        &mut app,
        50,
        finger_event_of(1, PointerPhase::Up, 80.0, 40.0),
    );
    finger_at(
        &mut app,
        60,
        finger_event_of(2, PointerPhase::Up, 10.0, 10.0),
    );

    assert_eq!(
        pointer_seen(),
        vec![
            (PointerPhase::Down, Point::new(60.0, 40.0)),
            (PointerPhase::Move, Point::new(70.0, 40.0)),
            (PointerPhase::Cancel, Point::new(70.0, 40.0)),
        ]
    );
}

#[test]
fn a_secondary_press_of_another_pointer_on_a_leaf_holding_a_finger_does_not_reach_it() {
    let mut app = started();

    finger_at(
        &mut app,
        10,
        finger_event_of(1, PointerPhase::Down, 20.0, 50.0),
    );
    let mut secondary = mouse(PointerPhase::Down, 60.0, 50.0);
    secondary.pointer = PointerId(2);
    secondary.button = Some(PointerButton::Secondary);
    let pressed = app.handle_event(at(20, HostEventKind::Pointer(secondary)));
    finger_at(
        &mut app,
        30,
        finger_event_of(1, PointerPhase::Up, 20.0, 50.0),
    );

    assert_eq!(pressed, EventOutcome::Ignored);
    assert_eq!(
        pointer_seen(),
        vec![
            (PointerPhase::Down, Point::new(20.0, 10.0)),
            (PointerPhase::Up, Point::new(20.0, 10.0)),
        ]
    );
}

#[test]
fn another_finger_s_press_that_starts_a_drag_cancels_a_leaf_s_hold_of_a_finger() {
    let mut app = started_with(pointer_taker_under_a_dragged_view);

    finger_at(
        &mut app,
        10,
        finger_event_of(1, PointerPhase::Down, 60.0, 40.0),
    );
    finger_at(
        &mut app,
        20,
        finger_event_of(2, PointerPhase::Down, 10.0, 10.0),
    );
    finger_at(
        &mut app,
        30,
        finger_event_of(1, PointerPhase::Up, 60.0, 40.0),
    );

    assert_eq!(
        pointer_seen(),
        vec![
            (PointerPhase::Down, Point::new(60.0, 40.0)),
            (PointerPhase::Cancel, Point::new(60.0, 40.0)),
        ]
    );
}

#[test]
fn a_mouse_s_move_without_a_press_reaches_the_leaf_under_it_and_a_leave_when_it_moves_off() {
    let mut app = started();

    let moved = mouse_at(&mut app, 10, PointerPhase::Move, 20.0, 50.0);
    mouse_at(&mut app, 20, PointerPhase::Move, 30.0, 60.0);
    let moved_off = mouse_at(&mut app, 30, PointerPhase::Move, 20.0, 20.0);
    mouse_at(&mut app, 40, PointerPhase::Move, 25.0, 20.0);

    assert_eq!(
        (moved, moved_off),
        (EventOutcome::Handled, EventOutcome::Ignored)
    );
    assert_eq!(
        pointer_seen(),
        vec![
            (PointerPhase::Move, Point::new(20.0, 10.0)),
            (PointerPhase::Move, Point::new(30.0, 20.0)),
            (PointerPhase::Leave, Point::new(20.0, -20.0)),
        ]
    );
}

#[test]
fn a_mouse_leaving_the_window_from_over_a_leaf_sends_the_leaf_a_leave() {
    let mut app = started();

    mouse_at(&mut app, 10, PointerPhase::Enter, 20.0, 50.0);
    mouse_at(&mut app, 20, PointerPhase::Leave, 20.0, 50.0);
    mouse_at(&mut app, 30, PointerPhase::Leave, 20.0, 50.0);

    assert_eq!(
        pointer_seen(),
        vec![
            (PointerPhase::Enter, Point::new(20.0, 10.0)),
            (PointerPhase::Leave, Point::new(20.0, 10.0)),
        ]
    );
}

#[test]
fn a_mouse_s_move_onto_a_view_over_a_leaf_sends_the_leaf_a_leave() {
    let mut app = started_with(pointer_taker_under_a_pressable_view);

    mouse_at(&mut app, 10, PointerPhase::Move, 60.0, 10.0);
    mouse_at(&mut app, 20, PointerPhase::Move, 10.0, 10.0);

    assert_eq!(
        pointer_seen(),
        vec![
            (PointerPhase::Move, Point::new(60.0, 10.0)),
            (PointerPhase::Leave, Point::new(10.0, 10.0)),
        ]
    );
}

#[test]
fn a_mouse_s_move_without_a_press_does_not_reach_a_leaf_that_does_not_take_the_pointer() {
    let mut app = started_with(focus_taker);

    mouse_at(&mut app, 10, PointerPhase::Move, 20.0, 20.0);

    assert_eq!(pointer_seen(), Vec::new());
}

#[test]
fn a_mouse_s_move_without_a_press_does_not_reach_a_leaf_while_a_finger_holds_it() {
    let mut app = started();

    finger_at(
        &mut app,
        10,
        finger_event_of(1, PointerPhase::Down, 20.0, 50.0),
    );
    let mut moved = mouse(PointerPhase::Move, 60.0, 50.0);
    moved.pointer = PointerId(2);
    app.handle_event(at(20, HostEventKind::Pointer(moved)));
    finger_at(
        &mut app,
        30,
        finger_event_of(1, PointerPhase::Up, 20.0, 50.0),
    );

    assert_eq!(
        pointer_seen(),
        vec![
            (PointerPhase::Down, Point::new(20.0, 10.0)),
            (PointerPhase::Up, Point::new(20.0, 10.0)),
        ]
    );
}

#[test]
fn a_mouse_s_move_after_its_release_off_the_leaf_holding_it_sends_the_leaf_a_leave() {
    let mut app = started();

    mouse_at(&mut app, 10, PointerPhase::Move, 20.0, 50.0);
    mouse_at(&mut app, 20, PointerPhase::Down, 20.0, 50.0);
    mouse_at(&mut app, 30, PointerPhase::Up, 20.0, 20.0);
    mouse_at(&mut app, 40, PointerPhase::Move, 25.0, 20.0);
    mouse_at(&mut app, 50, PointerPhase::Move, 30.0, 20.0);

    assert_eq!(
        pointer_seen(),
        vec![
            (PointerPhase::Move, Point::new(20.0, 10.0)),
            (PointerPhase::Down, Point::new(20.0, 10.0)),
            (PointerPhase::Up, Point::new(20.0, -20.0)),
            (PointerPhase::Leave, Point::new(25.0, -20.0)),
        ]
    );
}

#[test]
fn a_mouse_s_move_without_a_press_over_a_view_following_the_pointer_reaches_the_leaf_under_it() {
    let mut app = started_with(pointer_taker_under_a_view_following_the_pointer);

    mouse_at(&mut app, 10, PointerPhase::Move, 10.0, 10.0);

    assert_eq!(
        pointer_seen(),
        vec![(PointerPhase::Move, Point::new(10.0, 10.0))]
    );
}

#[test]
fn a_mouse_leaving_the_window_while_a_finger_holds_the_leaf_it_hovers_sends_no_leave() {
    let mut app = started();

    let mut hover = mouse(PointerPhase::Move, 60.0, 50.0);
    hover.pointer = PointerId(2);
    app.handle_event(at(10, HostEventKind::Pointer(hover)));
    finger_at(
        &mut app,
        20,
        finger_event_of(1, PointerPhase::Down, 20.0, 50.0),
    );
    hover.phase = PointerPhase::Leave;
    app.handle_event(at(30, HostEventKind::Pointer(hover)));
    finger_at(
        &mut app,
        40,
        finger_event_of(1, PointerPhase::Up, 20.0, 50.0),
    );
    hover.phase = PointerPhase::Move;
    app.handle_event(at(50, HostEventKind::Pointer(hover)));

    assert_eq!(
        pointer_seen(),
        vec![
            (PointerPhase::Move, Point::new(60.0, 10.0)),
            (PointerPhase::Down, Point::new(20.0, 10.0)),
            (PointerPhase::Up, Point::new(20.0, 10.0)),
            (PointerPhase::Move, Point::new(60.0, 10.0)),
        ]
    );
}

#[test]
fn a_mouse_leaving_the_window_while_it_holds_the_leaf_it_hovers_sends_the_leaf_one_leave() {
    let mut app = started();
    PRESS_USED.set(true);

    mouse_at(&mut app, 10, PointerPhase::Move, 20.0, 50.0);
    mouse_at(&mut app, 20, PointerPhase::Down, 20.0, 50.0);
    PRESS_USED.set(false);
    mouse_at(&mut app, 30, PointerPhase::Leave, 20.0, 50.0);

    assert_eq!(
        pointer_seen(),
        vec![
            (PointerPhase::Move, Point::new(20.0, 10.0)),
            (PointerPhase::Down, Point::new(20.0, 10.0)),
            (PointerPhase::Leave, Point::new(20.0, 10.0)),
        ]
    );
}

#[test]
fn a_mouse_s_move_over_a_leaf_while_a_view_holds_its_press_does_not_reach_the_leaf() {
    let mut app = started_with(pointer_taker_under_a_pressable_view);

    mouse_at(&mut app, 10, PointerPhase::Down, 10.0, 10.0);
    mouse_at(&mut app, 20, PointerPhase::Move, 60.0, 10.0);

    assert_eq!(pointer_seen(), Vec::new());
}

#[test]
fn a_mouse_s_move_after_its_press_on_a_bare_view_reaches_no_leaf_until_the_release() {
    let mut app = started_with(pointer_taker_under_a_bare_view);

    mouse_at(&mut app, 10, PointerPhase::Down, 10.0, 10.0);
    mouse_at(&mut app, 20, PointerPhase::Move, 60.0, 10.0);
    mouse_at(&mut app, 30, PointerPhase::Up, 60.0, 10.0);
    mouse_at(&mut app, 40, PointerPhase::Move, 70.0, 10.0);

    assert_eq!(
        pointer_seen(),
        vec![(PointerPhase::Move, Point::new(70.0, 10.0))]
    );
}

#[test]
fn a_mouse_s_move_after_its_press_on_the_bare_root_reaches_no_leaf_until_the_release() {
    let mut app =
        started_with(|values| pointer_taker_under_a_spacer(values).hit_kind(HitKind::Control));

    mouse_at(&mut app, 10, PointerPhase::Down, 200.0, 150.0);
    mouse_at(&mut app, 20, PointerPhase::Move, 20.0, 50.0);
    mouse_at(&mut app, 30, PointerPhase::Up, 20.0, 50.0);
    mouse_at(&mut app, 40, PointerPhase::Move, 30.0, 50.0);

    assert_eq!(
        pointer_seen(),
        vec![(PointerPhase::Move, Point::new(30.0, 10.0))]
    );
}

#[test]
fn a_view_whose_hit_kind_is_the_background_lets_a_press_through_to_the_leaf_under_the_views() {
    let mut app = started_with(pointer_taker_under_a_button_with_a_gap);

    mouse_at(&mut app, 10, PointerPhase::Down, 10.0, 10.0);
    mouse_at(&mut app, 20, PointerPhase::Up, 10.0, 10.0);
    mouse_at(&mut app, 30, PointerPhase::Down, 60.0, 10.0);
    mouse_at(&mut app, 40, PointerPhase::Up, 60.0, 10.0);

    assert_eq!(
        pointer_seen(),
        vec![
            (PointerPhase::Down, Point::new(10.0, 10.0)),
            (PointerPhase::Up, Point::new(10.0, 10.0)),
        ]
    );
}

#[test]
fn a_mouse_s_cancel_while_it_hovers_a_leaf_sends_the_leaf_a_leave() {
    let mut app = started();

    mouse_at(&mut app, 10, PointerPhase::Move, 20.0, 50.0);
    mouse_at(&mut app, 20, PointerPhase::Cancel, 20.0, 50.0);
    mouse_at(&mut app, 30, PointerPhase::Cancel, 20.0, 50.0);

    assert_eq!(
        pointer_seen(),
        vec![
            (PointerPhase::Move, Point::new(20.0, 10.0)),
            (PointerPhase::Leave, Point::new(20.0, 10.0)),
        ]
    );
}
