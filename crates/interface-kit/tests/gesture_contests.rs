use geometry::Point;
use host_contract::{
    App, HitKind, HostEventKind, NamedKey, PointerPhase, ScrollAxis, ScrollBar, ScrollerName,
};
use interface_kit::{
    DragDirection, Gesture, GesturePhase, Placing, Role, ScrollViewOptions, Style, View, button,
    column, leaf, scroll_view, shown_when,
};

use crate::bar_views::{TestApp, presses_drawn};
use crate::support::{ModalLeaf, finger, key, outlines_of_focus_rings, started_and_drawn};
use crate::view_tree::{Action, Values, at, frame_at, presses, sized};

const fn placed(x: f32, y: f32, width: f32, height: f32) -> Style {
    Style {
        placing: Placing::At(Point::new(x, y)),
        ..sized(width, height)
    }
}

fn deciding(app: &TestApp) -> Vec<String> {
    app.last_touch().unwrap_or_default().deciding
}

fn winner(app: &TestApp) -> Option<String> {
    app.last_touch()?.winner
}

fn tapped(name: &'static str, style: Style, action: Action) -> View<Action> {
    column(())
        .named(name)
        .style(style)
        .gesture(Gesture::tap(action))
}

fn scrolled(name: &'static str) -> View<Action> {
    scroll_view(
        ScrollViewOptions {
            scroller: ScrollerName(name),
            axis: ScrollAxis::Vertical,
            scroll_bar: ScrollBar::Hidden,
            line_length: 10.0,
        },
        column(()).style(sized(200.0, 900.0)),
    )
    .named(name)
    .style(placed(0.0, 0.0, 200.0, 200.0))
}

fn toolbar_over_a_scroller(_: &Values) -> View<Action> {
    column((
        scrolled("page"),
        tapped(
            "floating",
            placed(0.0, 0.0, 200.0, 40.0),
            Action::PressedInner,
        ),
        column((tapped("bold", sized(40.0, 40.0), Action::PressedInner),))
            .hit_kind(HitKind::Toolbar)
            .hit_kind_throughout(HitKind::Toolbar)
            .style(placed(0.0, 40.0, 200.0, 40.0)),
    ))
}

#[test]
fn the_toolbar_keeps_a_finger_from_the_scroller_under_it_and_another_view_does_not() {
    let mut app = started_and_drawn(toolbar_over_a_scroller);

    finger(&mut app, 1, 10, PointerPhase::Down, Point::new(20.0, 20.0));
    assert_eq!(deciding(&app), ["floating tap", "page scroll"]);
    finger(
        &mut app,
        1,
        20,
        PointerPhase::Cancel,
        Point::new(20.0, 20.0),
    );

    finger(&mut app, 1, 30, PointerPhase::Down, Point::new(20.0, 60.0));
    assert_eq!(deciding(&app), ["bold tap"]);
}

fn held_view_that_goes(values: &Values) -> View<Action> {
    column((
        shown_when(values.inner_shown, "held", (), |()| {
            column(())
                .named("held")
                .style(sized(100.0, 40.0))
                .gesture(Gesture::hold(Action::PressedInner))
        }),
        tapped("hider", placed(0.0, 100.0, 100.0, 40.0), Action::HideInner),
        presses(values),
    ))
}

#[test]
fn a_hold_on_a_view_that_goes_while_the_finger_rests_sends_nothing() {
    let mut app = started_and_drawn(held_view_that_goes);

    finger(&mut app, 1, 10, PointerPhase::Down, Point::new(20.0, 20.0));
    finger(&mut app, 2, 20, PointerPhase::Down, Point::new(20.0, 120.0));
    finger(&mut app, 2, 30, PointerPhase::Up, Point::new(20.0, 120.0));
    assert_eq!(presses_drawn(&mut app, 40), [Action::HideInner]);
    app.handle_event(at(510, HostEventKind::Wake));

    assert_eq!(presses_drawn(&mut app, 520), [Action::HideInner]);
}

fn view_a_modal_overlay_comes_over(values: &Values) -> View<Action> {
    column((
        tapped("card", sized(100.0, 40.0), Action::PressedInner),
        tapped("opener", placed(0.0, 100.0, 100.0, 40.0), Action::HideInner),
        presses(values),
    ))
    .overlay(
        values.inner_shown.map(|shown| !*shown),
        "modal overlay",
        (),
        |()| leaf("modal", ModalLeaf),
    )
}

#[test]
fn a_tap_under_a_modal_overlay_that_opened_while_the_finger_was_down_sends_nothing() {
    let mut app = started_and_drawn(view_a_modal_overlay_comes_over);

    finger(&mut app, 1, 10, PointerPhase::Down, Point::new(20.0, 20.0));
    finger(&mut app, 2, 20, PointerPhase::Down, Point::new(20.0, 120.0));
    finger(&mut app, 2, 30, PointerPhase::Up, Point::new(20.0, 120.0));
    app.draw_frame(frame_at(40));
    finger(&mut app, 1, 50, PointerPhase::Up, Point::new(20.0, 20.0));

    assert_eq!(presses_drawn(&mut app, 60), [Action::HideInner]);
}

fn dragged_view_a_modal_overlay_comes_over(values: &Values) -> View<Action> {
    column((
        column(()).style(sized(100.0, 40.0)).gesture(Gesture::drag(
            &[DragDirection::Right],
            |drag| match drag.phase {
                GesturePhase::Ended => Action::PressedOuter,
                _ => Action::PressedInner,
            },
        )),
        tapped("opener", placed(0.0, 100.0, 100.0, 40.0), Action::HideInner),
        presses(values),
    ))
    .overlay(
        values.inner_shown.map(|shown| !*shown),
        "modal overlay",
        (),
        |()| leaf("modal", ModalLeaf),
    )
}

#[test]
fn a_drag_that_won_is_told_that_it_ended_though_a_modal_overlay_opened_meanwhile() {
    let mut app = started_and_drawn(dragged_view_a_modal_overlay_comes_over);

    finger(&mut app, 1, 10, PointerPhase::Down, Point::new(20.0, 20.0));
    finger(&mut app, 1, 20, PointerPhase::Move, Point::new(40.0, 20.0));
    finger(&mut app, 2, 30, PointerPhase::Down, Point::new(20.0, 120.0));
    finger(&mut app, 2, 40, PointerPhase::Up, Point::new(20.0, 120.0));
    app.draw_frame(frame_at(50));
    finger(&mut app, 1, 60, PointerPhase::Up, Point::new(40.0, 20.0));

    assert_eq!(
        presses_drawn(&mut app, 70),
        [
            Action::PressedInner,
            Action::HideInner,
            Action::PressedOuter
        ]
    );
}

fn two_held_views(values: &Values) -> View<Action> {
    column((
        column(())
            .named("upper")
            .style(sized(100.0, 40.0))
            .gesture(Gesture::hold(Action::PressedInner)),
        column(())
            .named("lower")
            .style(sized(100.0, 40.0))
            .gesture(Gesture::hold(Action::PressedOuter)),
        presses(values),
    ))
}

#[test]
fn two_fingers_are_two_contests_each_with_its_own_time() {
    let mut app = started_and_drawn(two_held_views);

    finger(&mut app, 1, 10, PointerPhase::Down, Point::new(20.0, 20.0));
    finger(&mut app, 2, 200, PointerPhase::Down, Point::new(20.0, 60.0));
    app.handle_event(at(510, HostEventKind::Wake));
    assert_eq!(presses_drawn(&mut app, 520), [Action::PressedInner]);
    app.handle_event(at(700, HostEventKind::Wake));

    assert_eq!(
        presses_drawn(&mut app, 710),
        [Action::PressedInner, Action::PressedOuter]
    );
}

fn drag_inside_a_press_that_acts_as_it_goes_down(values: &Values) -> View<Action> {
    column((
        column((column(())
            .named("dragged")
            .style(sized(40.0, 40.0))
            .gesture(Gesture::drag(&[DragDirection::Right], |_| {
                Action::PressedInner
            })),))
        .on_press(Action::PressedOuter)
        .style(sized(100.0, 40.0)),
        presses(values),
    ))
}

#[test]
fn a_press_of_the_older_routing_that_acts_as_it_goes_down_takes_the_finger() {
    let mut app = started_and_drawn(drag_inside_a_press_that_acts_as_it_goes_down);

    finger(&mut app, 1, 10, PointerPhase::Down, Point::new(20.0, 20.0));
    assert_eq!(winner(&app).as_deref(), Some("older routing"));
    finger(&mut app, 1, 20, PointerPhase::Move, Point::new(60.0, 20.0));

    assert_eq!(presses_drawn(&mut app, 30), [Action::PressedOuter]);
}

fn tapped_view_in_front_of_an_older_button(values: &Values) -> View<Action> {
    column((
        column(())
            .on_release(Action::PressedOuter)
            .style(placed(0.0, 0.0, 100.0, 40.0)),
        column(())
            .style(placed(0.0, 0.0, 100.0, 40.0))
            .gesture(Gesture::drag(&[DragDirection::Right], |_| {
                Action::PressedInner
            })),
        presses(values),
    ))
}

#[test]
fn a_button_of_the_older_routing_behind_a_view_with_a_gesture_is_not_pressed() {
    let mut app = started_and_drawn(tapped_view_in_front_of_an_older_button);

    finger(&mut app, 1, 10, PointerPhase::Down, Point::new(20.0, 20.0));
    finger(&mut app, 1, 20, PointerPhase::Up, Point::new(20.0, 20.0));

    assert_eq!(presses_drawn(&mut app, 30), []);
}

#[derive(Clone, Debug)]
enum StepperAction {
    Next,
    Dragged,
}

fn gestures_behind_a_boundary(values: &Values) -> View<Action> {
    let stepper: View<StepperAction> = column(())
        .style(sized(100.0, 40.0))
        .gesture(Gesture::tap(StepperAction::Next))
        .gesture(Gesture::drag(&[DragDirection::Right], |_| {
            StepperAction::Dragged
        }));
    column((
        stepper.map_actions(|action| match action {
            StepperAction::Next => Action::PressedInner,
            StepperAction::Dragged => Action::PressedOuter,
        }),
        presses(values),
    ))
}

#[test]
fn a_gesture_behind_a_boundary_sends_its_parent_s_action() {
    let mut app = started_and_drawn(gestures_behind_a_boundary);

    finger(&mut app, 1, 10, PointerPhase::Down, Point::new(20.0, 20.0));
    finger(&mut app, 1, 20, PointerPhase::Up, Point::new(20.0, 20.0));
    finger(
        &mut app,
        1,
        1000,
        PointerPhase::Down,
        Point::new(20.0, 20.0),
    );
    finger(
        &mut app,
        1,
        1010,
        PointerPhase::Move,
        Point::new(60.0, 20.0),
    );

    assert_eq!(
        presses_drawn(&mut app, 1020),
        [Action::PressedInner, Action::PressedOuter]
    );
}

fn tapped_and_double_tapped(values: &Values) -> View<Action> {
    column((
        tapped("card", sized(100.0, 100.0), Action::PressedInner)
            .gesture(Gesture::double_tap(Action::PressedOuter)),
        presses(values),
    ))
}

#[test]
fn a_finger_that_went_off_and_came_back_is_no_first_tap_of_a_double_tap() {
    let mut app = started_and_drawn(tapped_and_double_tapped);
    let card = Point::new(50.0, 50.0);

    finger(&mut app, 1, 10, PointerPhase::Down, card);
    finger(&mut app, 1, 40, PointerPhase::Move, Point::new(50.0, 20.0));
    finger(&mut app, 1, 80, PointerPhase::Move, card);
    finger(&mut app, 1, 100, PointerPhase::Up, card);
    finger(&mut app, 1, 200, PointerPhase::Down, card);
    finger(&mut app, 1, 210, PointerPhase::Up, card);

    assert_eq!(presses_drawn(&mut app, 220), [Action::PressedInner]);
}

fn hold_that_opens_a_modal_overlay_and_a_drag(values: &Values) -> View<Action> {
    column((
        column(()).style(sized(100.0, 40.0)).gestures_together(
            Gesture::hold(Action::HideInner),
            Gesture::drag(&[DragDirection::Right], |_| Action::PressedInner),
            "a held card goes on to be dragged",
        ),
        presses(values),
    ))
    .overlay(
        values.inner_shown.map(|shown| !*shown),
        "modal overlay",
        (),
        |()| leaf("modal", ModalLeaf),
    )
}

#[test]
fn a_drag_beside_a_hold_that_opened_a_modal_overlay_does_not_win_under_it() {
    let mut app = started_and_drawn(hold_that_opens_a_modal_overlay_and_a_drag);

    finger(&mut app, 1, 10, PointerPhase::Down, Point::new(20.0, 20.0));
    app.handle_event(at(510, HostEventKind::Wake));
    app.draw_frame(frame_at(520));
    finger(&mut app, 1, 530, PointerPhase::Move, Point::new(40.0, 20.0));
    finger(&mut app, 1, 540, PointerPhase::Up, Point::new(40.0, 20.0));

    assert_eq!(presses_drawn(&mut app, 550), [Action::HideInner]);
}

fn button_beside_a_view_that_takes_everything(values: &Values) -> View<Action> {
    column((
        button("Go")
            .style(sized(100.0, 40.0))
            .describe(Role::Button, "Go")
            .on_press(Action::PressedInner),
        column(())
            .style(sized(100.0, 40.0))
            .gesture(Gesture::everything(|_| Action::PressedOuter)),
        presses(values),
    ))
}

#[test]
fn a_finger_whose_view_takes_everything_puts_the_focus_ring_out() {
    let mut app = started_and_drawn(button_beside_a_view_that_takes_everything);
    key(&mut app, 10, NamedKey::Tab);
    assert_eq!(
        outlines_of_focus_rings(&app.draw_frame(frame_at(20))).len(),
        1
    );

    finger(&mut app, 1, 30, PointerPhase::Down, Point::new(20.0, 60.0));

    assert_eq!(
        outlines_of_focus_rings(&app.draw_frame(frame_at(40))).len(),
        0
    );
}
