use std::cell::{Cell, RefCell};

use drawing::DisplayList;
use geometry::{Point, Size};
use host_contract::{
    App, EventOutcome, HostEventKind, HostTime, PointerButton, PointerEvent, PointerPhase,
};
use interface_kit::{DrawContext, KitApp, Leaf, LeafContext, View, column, leaf};

use crate::support::mouse;
use crate::view_tree::{Action, Model, Values, at, sized, started_app};

thread_local! {
    static POINTER_SEEN: RefCell<Vec<(PointerPhase, Point)>> = const { RefCell::new(Vec::new()) };
    static PRESS_USED: Cell<bool> = const { Cell::new(true) };
}

struct PointerTaker;

impl Leaf<Action> for PointerTaker {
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

fn pointer_taker_under_a_spacer(_: &Values) -> View<Action> {
    column((
        column(()).named("spacer").style(sized(100.0, 40.0)),
        leaf("pointer taker", PointerTaker),
    ))
    .named("root")
}

fn started() -> KitApp<Model, Values, Action> {
    POINTER_SEEN.with_borrow_mut(Vec::clear);
    PRESS_USED.set(true);
    started_app(pointer_taker_under_a_spacer, Size::new(300.0, 200.0), 1.0)
}

fn pointer_seen() -> Vec<(PointerPhase, Point)> {
    POINTER_SEEN.with_borrow(Clone::clone)
}

fn mouse_at(
    app: &mut KitApp<Model, Values, Action>,
    millis: u64,
    phase: PointerPhase,
    x: f32,
    y: f32,
) -> EventOutcome {
    app.handle_event(at(millis, HostEventKind::Pointer(mouse(phase, x, y))))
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
fn a_secondary_press_on_a_leaf_that_takes_the_pointer_is_not_taken() {
    let mut app = started();

    let mut secondary = mouse(PointerPhase::Down, 20.0, 50.0);
    secondary.button = Some(PointerButton::Secondary);
    let outcome = app.handle_event(at(10, HostEventKind::Pointer(secondary)));

    assert_eq!(outcome, EventOutcome::Ignored);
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
