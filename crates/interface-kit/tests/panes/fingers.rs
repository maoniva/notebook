use std::cell::RefCell;

use drawing::DisplayList;
use geometry::{Point, Size};
use host_contract::{
    App, EventOutcome, HitKind, HostEventKind, HostTime, PointerButton, PointerEvent, PointerId,
    PointerKind, PointerPhase,
};
use interface_kit::{
    ControlSizes, DescribesControls, DrawContext, Leaf, LeafContext, Length, ListLook, ListRows,
    Picture, Placing, Role, RowSwipe, SliderAmounts, SliderEvents, Style, View, column, leaf, list,
    slider,
};
use reactive_values::Reactive;

use super::{
    Action, Asked, FIRST, FingerHeard, LAST, MIDDLE, Run, Values, fill_pane, pane_content,
    panes_with, started, started_with,
};
use crate::support::{finger_event_of, pointer};
use crate::view_tree::{at, frame_at};

fn toolbar_content(_: ()) -> View<Action> {
    column((column(())
        .named("toolbar")
        .style(Style {
            width: Length::Fill,
            height: Length::Fixed(100.0),
            ..Style::COLUMN
        })
        .hit_kind(HitKind::Toolbar),))
    .named("pane content")
    .draw(fill_pane)
}

fn followed_content(_: ()) -> View<Action> {
    column(())
        .named("followed")
        .style(Style {
            width: Length::Fill,
            height: Length::Fill,
            ..Style::COLUMN
        })
        .on_pointer(Action::Followed)
}

fn control_view(height: Length) -> View<Action> {
    column(())
        .named("control")
        .style(Style {
            width: Length::Fill,
            height,
            ..Style::COLUMN
        })
        .hit_kind(HitKind::Control)
}

fn selection_handle_content(_: ()) -> View<Action> {
    column(())
        .named("selection handle")
        .style(Style {
            width: Length::Fill,
            height: Length::Fill,
            ..Style::COLUMN
        })
        .hit_kind(HitKind::SelectionHandle)
}

fn control_content(_: ()) -> View<Action> {
    control_view(Length::Fill)
}

fn control_above_bare_content(_: ()) -> View<Action> {
    column((control_view(Length::Fixed(100.0)),)).named("pane content")
}

thread_local! {
    static HEARD_BY_LEAF: RefCell<Vec<(PointerPhase, PointerId)>> = const { RefCell::new(Vec::new()) };
}

struct PointerTakingLeaf;

impl Leaf<Action> for PointerTakingLeaf {
    fn measure(&self) -> Size {
        Size::new(0.0, 0.0)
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
        HEARD_BY_LEAF.with_borrow_mut(|heard| heard.push((pointer.phase, pointer.pointer)));
        EventOutcome::Handled
    }
}

fn pointer_taking_leaf(placing: Placing) -> View<Action> {
    leaf("pointer taker", PointerTakingLeaf).style(Style {
        width: Length::Fill,
        height: Length::Fill,
        placing,
        ..Style::COLUMN
    })
}

fn pointer_taking_leaf_content(_: ()) -> View<Action> {
    pointer_taking_leaf(Placing::InTurn)
}

fn leaf_under_the_panes() -> View<Action> {
    pointer_taking_leaf(Placing::At(Point::new(0.0, 0.0)))
}

fn heard_by_leaf() -> Vec<(PointerPhase, PointerId)> {
    HEARD_BY_LEAF.with_borrow(Clone::clone)
}

fn panes_with_a_toolbar(values: &Values) -> View<Action> {
    panes_with(values, toolbar_content)
}

fn panes_with_a_followed_view(values: &Values) -> View<Action> {
    panes_with(values, followed_content)
}

fn panes_taking_the_pointer_over_a_leaf(values: &Values) -> View<Action> {
    column((leaf_under_the_panes(), panes_with(values, control_content))).named("root")
}

fn panes_taking_no_pointer_over_a_leaf(values: &Values) -> View<Action> {
    column((leaf_under_the_panes(), panes_with(values, pane_content))).named("root")
}

fn panes_with_a_control_above_bare_content_over_a_leaf(values: &Values) -> View<Action> {
    column((
        leaf_under_the_panes(),
        panes_with(values, control_above_bare_content),
    ))
    .named("root")
}

#[test]
fn a_pan_where_the_pane_takes_no_pointer_cancels_the_finger_for_the_leaf_under_the_panes() {
    HEARD_BY_LEAF.with_borrow_mut(Vec::clear);
    let mut run = started_with(panes_taking_no_pointer_over_a_leaf);
    run.finger(PointerPhase::Down, 200.0, 0);
    run.finger(PointerPhase::Move, 210.0, 10);
    let started = run.finger(PointerPhase::Move, 220.0, 20);
    run.finger(PointerPhase::Move, 260.0, 30);
    assert!(started.pan_started());
    assert_eq!(run.middle_at(30), 40.0);
    assert_eq!(
        heard_by_leaf(),
        [
            (PointerPhase::Down, PointerId(0)),
            (PointerPhase::Move, PointerId(0)),
            (PointerPhase::Cancel, PointerId(0))
        ]
    );
}

#[derive(Clone, Copy)]
struct NoProps;

fn described_row(key: u64, _: Reactive<u64>, _: NoProps) -> View<Action> {
    column(()).describe(Role::ListRow, format!("Row {key}"))
}

const fn row_menu(key: u64, _: Point) -> Action {
    Action::RowMenu(key)
}

fn swiped_rows(_: ()) -> View<Action> {
    list(
        "rows",
        Reactive::new("rows", vec![1_u64, 2]),
        ListRows {
            key_of: |key: &u64| *key,
            props: NoProps,
            set_up: described_row,
            on_press: Some(Action::RowPressed),
            on_menu: Some(row_menu),
        },
        ListLook {
            scroller: host_contract::ScrollerName("rows"),
            room_above: 0.0,
            room_below: 0.0,
            sizes: ControlSizes::MOUSE,
        },
    )
    .style(Style {
        width: Length::Fill,
        height: Length::Fill,
        ..Style::COLUMN
    })
    .row_swipe(
        RowSwipe {
            label: "Swipe",
            picture: Picture { steps: &[] },
            action: |_| Action::RowSwiped,
        },
        true,
    )
}

fn panes_with_swiped_rows(values: &Values) -> View<Action> {
    panes_with(values, swiped_rows)
}

#[test]
fn a_finger_that_leans_into_a_row_s_swipe_is_left_to_the_row_and_never_pans_the_panes() {
    let mut run = started_with(panes_with_swiped_rows);
    run.finger_at(PointerPhase::Down, Point::new(40.0, 20.0), 0);
    run.finger_at(PointerPhase::Move, Point::new(46.0, 20.0), 10);
    let further = run.finger_at(PointerPhase::Move, Point::new(80.0, 20.0), 20);
    assert!(!further.pan_started());
    assert_eq!(run.middle_at(20), 0.0);
    let first_row = run
        .app
        .control_descriptions()
        .as_slice()
        .iter()
        .find(|description| description.label == "Row 1")
        .expect("the first row is described")
        .rect;
    assert_eq!(first_row.origin.x, 36.0);
}

fn drag_the_first_row_right_mid_settle(run: &mut Run) -> bool {
    run.finger_at(PointerPhase::Down, Point::new(350.0, 20.0), 50);
    run.finger_at(PointerPhase::Move, Point::new(356.0, 20.0), 60);
    let further = run.finger_at(PointerPhase::Move, Point::new(390.0, 20.0), 70);
    further.pan_started()
}

fn left_edges_of_the_rows(run: &mut Run, millis: u64) -> Vec<f32> {
    run.app.draw_frame(frame_at(millis));
    let rows = run.app.control_descriptions();
    rows.as_slice()
        .iter()
        .filter(|row| row.role == Role::ListRow)
        .map(|row| row.rect.origin.x)
        .collect()
}

#[test]
fn a_finger_on_a_row_of_the_pane_the_panes_are_leaving_pans_them_and_never_swipes_the_row() {
    let mut run = started_with(panes_with_swiped_rows);
    run.ask(Asked::Show(FIRST), 0);
    assert_eq!(run.middle_at(50), 80.32);
    assert!(drag_the_first_row_right_mid_settle(&mut run));
    assert_eq!(left_edges_of_the_rows(&mut run, 70), [88.0, 88.0]);
}

#[test]
fn a_finger_that_goes_diagonally_from_a_row_of_the_pane_the_panes_are_leaving_never_swipes_the_row()
{
    let mut run = started_with(panes_with_swiped_rows);
    run.ask(Asked::Show(FIRST), 0);
    assert_eq!(run.middle_at(50), 80.32);
    run.finger_at(PointerPhase::Down, Point::new(250.0, 20.0), 50);
    run.finger_at(PointerPhase::Move, Point::new(259.0, 30.0), 60);
    run.finger_at(PointerPhase::Move, Point::new(290.0, 32.0), 70);
    run.finger_at(PointerPhase::Move, Point::new(380.0, 32.0), 80);
    assert_eq!(left_edges_of_the_rows(&mut run, 80), [88.0, 88.0]);
    run.finger_at(PointerPhase::Up, Point::new(380.0, 32.0), 90);
    assert_eq!(run.model.borrow().row_swipes, 0);
}

#[test]
fn a_row_beside_the_narrower_pane_the_panes_rest_on_still_swipes() {
    let mut run = started_with(panes_with_swiped_rows);
    run.ask(Asked::JumpTo(LAST), 0);
    assert_eq!(run.middle_at(0), -240.0);
    run.finger_at(PointerPhase::Down, Point::new(50.0, 20.0), 50);
    run.finger_at(PointerPhase::Move, Point::new(56.0, 20.0), 60);
    run.finger_at(PointerPhase::Move, Point::new(90.0, 20.0), 70);
    let edges = left_edges_of_the_rows(&mut run, 70);
    assert_eq!(edges[0] - edges[1], 28.0);
}

#[test]
fn a_finger_on_a_row_of_the_pane_the_panes_are_coming_to_swipes_the_row_and_never_pans() {
    let mut run = started_with(panes_with_swiped_rows);
    run.ask(Asked::JumpTo(FIRST), 0);
    run.ask(Asked::Show(MIDDLE), 0);
    assert_eq!(run.middle_at(50), 319.68);
    assert!(!drag_the_first_row_right_mid_settle(&mut run));
    assert_eq!(left_edges_of_the_rows(&mut run, 70), [352.0, 324.0]);
}

fn pressed_view(height: Length) -> View<Action> {
    column(())
        .named("pressed")
        .style(Style {
            width: Length::Fill,
            height,
            ..Style::COLUMN
        })
        .on_press(Action::Pressed)
}

fn pressed_content(_: ()) -> View<Action> {
    pressed_view(Length::Fill)
}

fn panes_with_a_pressed_view(values: &Values) -> View<Action> {
    panes_with(values, pressed_content)
}

fn pressed_above_bare_content(_: ()) -> View<Action> {
    column((pressed_view(Length::Fixed(100.0)),))
        .named("pane content")
        .draw(fill_pane)
}

fn panes_with_a_pressed_view_above_bare_content(values: &Values) -> View<Action> {
    panes_with(values, pressed_above_bare_content)
}

#[test]
fn a_touch_that_goes_down_on_a_view_s_press_never_pans() {
    let mut run = started_with(panes_with_a_pressed_view);
    run.finger(PointerPhase::Down, 200.0, 0);
    run.finger(PointerPhase::Move, 220.0, 10);
    let moved = run.finger(PointerPhase::Move, 300.0, 20);
    run.finger(PointerPhase::Up, 300.0, 30);
    assert!(!moved.pan_started());
    assert_eq!(run.middle_at(30), 0.0);
}

fn released_content(_: ()) -> View<Action> {
    column(())
        .named("released")
        .style(Style {
            width: Length::Fill,
            height: Length::Fill,
            ..Style::COLUMN
        })
        .on_release(Action::Pressed)
}

fn panes_with_a_released_view(values: &Values) -> View<Action> {
    panes_with(values, released_content)
}

#[test]
fn a_touch_held_on_a_press_that_waits_for_its_release_pans_and_presses_nothing() {
    let mut run = started_with(panes_with_a_released_view);
    run.finger(PointerPhase::Down, 200.0, 0);
    let started = run.finger(PointerPhase::Move, 220.0, 20);
    run.finger(PointerPhase::Move, 260.0, 30);
    run.finger(PointerPhase::Up, 260.0, 40);
    assert!(started.pan_started());
    assert_eq!(run.model.borrow().presses, 0);
}

#[test]
fn a_tap_on_a_press_that_waits_for_its_release_inside_the_panes_presses_it_on_the_lift() {
    let mut run = started_with(panes_with_a_released_view);
    run.finger(PointerPhase::Down, 200.0, 0);
    assert_eq!(run.model.borrow().presses, 0);
    run.finger(PointerPhase::Up, 200.0, 40);
    assert_eq!(run.model.borrow().presses, 1);
}

#[test]
fn a_touch_on_bare_content_pans_after_a_touch_a_view_s_press_took_has_lifted() {
    let mut run = started_with(panes_with_a_pressed_view_above_bare_content);
    run.finger_at(PointerPhase::Down, Point::new(200.0, 50.0), 0);
    let pressed = run.finger_at(PointerPhase::Move, Point::new(300.0, 50.0), 20);
    run.finger_at(PointerPhase::Up, Point::new(300.0, 50.0), 30);
    run.finger(PointerPhase::Down, 200.0, 40);
    let bare = run.finger(PointerPhase::Move, 300.0, 60);
    assert!(!pressed.pan_started());
    assert!(bare.pan_started());
}

#[test]
fn a_tap_on_a_row_inside_the_panes_presses_the_row_on_the_lift() {
    let mut run = started_with(panes_with_swiped_rows);
    run.finger_at(PointerPhase::Down, Point::new(200.0, 20.0), 0);
    assert_eq!(run.model.borrow().rows_pressed, Vec::<u64>::new());
    run.finger_at(PointerPhase::Up, Point::new(200.0, 20.0), 100);
    assert_eq!(run.model.borrow().rows_pressed, [1]);
}

#[test]
fn a_finger_on_a_pressed_row_moving_left_pans_the_panes_and_never_presses_the_row() {
    let mut run = started_with(panes_with_swiped_rows);
    run.finger_at(PointerPhase::Down, Point::new(200.0, 20.0), 0);
    run.finger_at(PointerPhase::Move, Point::new(190.0, 20.0), 10);
    let started = run.finger_at(PointerPhase::Move, Point::new(180.0, 20.0), 20);
    run.finger_at(PointerPhase::Move, Point::new(140.0, 20.0), 30);
    run.finger_at(PointerPhase::Up, Point::new(140.0, 20.0), 40);
    assert!(started.pan_started());
    assert_eq!(run.model.borrow().rows_pressed, Vec::<u64>::new());
}

#[test]
fn a_pan_from_a_row_lets_go_of_the_row_s_hold_so_a_later_tap_presses_it_once() {
    let mut run = started_with(panes_with_swiped_rows);
    run.finger_at(PointerPhase::Down, Point::new(200.0, 20.0), 0);
    run.finger_at(PointerPhase::Move, Point::new(180.0, 20.0), 20);
    run.finger_at(PointerPhase::Move, Point::new(140.0, 20.0), 30);
    run.finger_at(PointerPhase::Up, Point::new(140.0, 20.0), 40);
    run.ask(Asked::JumpTo(MIDDLE), 50);
    assert_eq!(run.middle_at(50), 0.0);
    run.finger_at(PointerPhase::Down, Point::new(200.0, 20.0), 60);
    run.finger_at(PointerPhase::Up, Point::new(200.0, 20.0), 70);
    assert_eq!(run.model.borrow().rows_pressed, [1]);
}

fn hold_a_row_until_its_menu_opens_then_move_to(
    run: &mut Run,
    moved_to_x: [f32; 2],
) -> [FingerHeard; 3] {
    run.finger_at(PointerPhase::Down, Point::new(200.0, 20.0), 0);
    run.app.handle_event(at(500, HostEventKind::Wake));
    let moved = run.finger_at(PointerPhase::Move, Point::new(moved_to_x[0], 20.0), 510);
    let further = run.finger_at(PointerPhase::Move, Point::new(moved_to_x[1], 20.0), 520);
    let up = run.finger_at(PointerPhase::Up, Point::new(moved_to_x[1], 20.0), 530);
    [moved, further, up]
}

#[test]
fn a_finger_held_on_a_row_until_its_menu_opens_then_moved_leaves_the_panes_where_they_lie() {
    let mut run = started_with(panes_with_swiped_rows);
    let [moved, further, up] =
        hold_a_row_until_its_menu_opens_then_move_to(&mut run, [180.0, 100.0]);
    assert_eq!(run.model.borrow().row_menus, [1]);
    assert!(!moved.pan_started() && !further.pan_started());
    assert_eq!(up.settled(), None);
    assert_eq!(run.middle_at(3000), 0.0);
    assert_eq!(run.model.borrow().rows_pressed, Vec::<u64>::new());
}

#[test]
fn a_finger_held_on_a_row_until_its_menu_opens_then_moved_right_neither_pans_nor_swipes_the_row() {
    let mut run = started_with(panes_with_swiped_rows);
    let [moved, further, _] =
        hold_a_row_until_its_menu_opens_then_move_to(&mut run, [220.0, 300.0]);
    assert!(!moved.pan_started() && !further.pan_started());
    assert_eq!(run.middle_at(3000), 0.0);
    assert_eq!(run.model.borrow().row_swipes, 0);
    assert_eq!(run.model.borrow().row_menus, [1]);
}

#[test]
fn a_touch_that_starts_over_a_toolbar_never_pans() {
    let mut run = started_with(panes_with_a_toolbar);
    run.finger_at(PointerPhase::Down, Point::new(200.0, 50.0), 0);
    let moved = run.finger_at(PointerPhase::Move, Point::new(300.0, 50.0), 20);
    assert!(!moved.pan_started());
    assert_eq!(run.middle_at(20), 0.0);
    run.finger_at(PointerPhase::Up, Point::new(300.0, 50.0), 30);
    run.finger(PointerPhase::Down, 200.0, 40);
    let below = run.finger(PointerPhase::Move, 300.0, 60);
    assert!(below.pan_started());
}

#[test]
fn a_pans_start_sends_the_views_pan_started_action_with_the_finger_and_its_time_and_takes_the_moves()
 {
    let mut run = started();
    let down = run.finger(PointerPhase::Down, 200.0, 0);
    let short = run.finger(PointerPhase::Move, 210.0, 10);
    let started = run.finger(PointerPhase::Move, 220.0, 20);
    let panning = run.finger(PointerPhase::Move, 240.0, 30);
    let up = run.finger(PointerPhase::Up, 240.0, 40);
    assert_eq!(
        [
            down.outcome,
            short.outcome,
            started.outcome,
            panning.outcome,
            up.outcome
        ],
        [
            EventOutcome::Ignored,
            EventOutcome::Ignored,
            EventOutcome::Handled,
            EventOutcome::Handled,
            EventOutcome::Handled
        ]
    );
    assert_eq!(
        started.sent.pan_started,
        Some((
            pointer(PointerKind::Finger, PointerPhase::Move, 220.0, 300.0),
            HostTime(std::time::Duration::from_millis(20))
        ))
    );
    assert_eq!(panning.sent.pan_started, None);
}

#[test]
fn a_pans_start_cancels_the_finger_for_the_view_following_it_under_the_panes() {
    let mut run = started_with(panes_with_a_followed_view);
    run.finger(PointerPhase::Down, 200.0, 0);
    run.finger(PointerPhase::Move, 210.0, 10);
    run.finger(PointerPhase::Move, 220.0, 20);
    run.finger(PointerPhase::Move, 260.0, 30);
    run.finger(PointerPhase::Up, 260.0, 40);
    let millis = |millis| HostTime(std::time::Duration::from_millis(millis));
    assert_eq!(
        run.model.borrow().followed,
        [
            (PointerPhase::Down, millis(0)),
            (PointerPhase::Move, millis(10)),
            (PointerPhase::Cancel, millis(20))
        ]
    );
    assert_eq!(run.middle_at(40), 40.0);
}

#[test]
fn a_pan_where_the_pane_takes_the_pointer_gives_the_leaf_under_the_panes_nothing_of_the_finger() {
    HEARD_BY_LEAF.with_borrow_mut(Vec::clear);
    let mut run = started_with(panes_taking_the_pointer_over_a_leaf);
    run.finger(PointerPhase::Down, 200.0, 0);
    run.finger(PointerPhase::Move, 210.0, 10);
    run.finger(PointerPhase::Move, 220.0, 20);
    run.finger(PointerPhase::Move, 260.0, 30);
    run.finger(PointerPhase::Up, 260.0, 40);
    assert_eq!(heard_by_leaf(), []);
    assert_eq!(run.middle_at(40), 40.0);
}

#[test]
fn a_mouse_press_on_a_view_that_takes_the_pointer_reaches_no_leaf_under_it() {
    HEARD_BY_LEAF.with_borrow_mut(Vec::clear);
    let mut run = started_with(panes_with_a_control_above_bare_content_over_a_leaf);
    let mouse = |phase, button, y| PointerEvent {
        button: Some(button),
        ..pointer(PointerKind::Mouse, phase, 200.0, y)
    };
    for (millis, button) in [(0, PointerButton::Primary), (20, PointerButton::Secondary)] {
        let down = run.app.handle_event(at(
            millis,
            HostEventKind::Pointer(mouse(PointerPhase::Down, button, 50.0)),
        ));
        run.app.handle_event(at(
            millis + 10,
            HostEventKind::Pointer(mouse(PointerPhase::Up, button, 50.0)),
        ));
        assert_eq!(down, EventOutcome::Handled);
    }
    assert_eq!(heard_by_leaf(), []);
    run.app.handle_event(at(
        40,
        HostEventKind::Pointer(mouse(PointerPhase::Down, PointerButton::Primary, 300.0)),
    ));
    let heard_below_the_control = heard_by_leaf().into_iter().map(|(phase, _)| phase);
    assert!(heard_below_the_control.eq([PointerPhase::Down]));
}

#[test]
fn the_panes_settling_sends_the_views_settled_action_with_the_time_of_the_lift() {
    let mut run = started();
    run.finger(PointerPhase::Down, 200.0, 0);
    run.finger(PointerPhase::Move, 220.0, 20);
    run.finger(PointerPhase::Move, 260.0, 30);
    let up = run.finger(PointerPhase::Up, 260.0, 330);
    assert_eq!(
        up.sent.settled_at,
        Some(HostTime(std::time::Duration::from_millis(330)))
    );
}

#[test]
fn a_mouse_never_pans_the_panes() {
    let mut run = started();
    let mouse = |phase, x| pointer(PointerKind::Mouse, phase, x, 300.0);
    run.app.handle_event(at(
        0,
        HostEventKind::Pointer(mouse(PointerPhase::Down, 200.0)),
    ));
    run.app.handle_event(at(
        20,
        HostEventKind::Pointer(mouse(PointerPhase::Move, 300.0)),
    ));
    assert_eq!(run.middle_at(20), 0.0);
}

#[test]
fn a_second_finger_going_down_mid_pan_leaves_the_pan_to_the_first_which_settles_the_panes_on_its_lift()
 {
    let mut run = started();
    run.finger(PointerPhase::Down, 200.0, 0);
    run.finger(PointerPhase::Move, 220.0, 10);
    run.finger(PointerPhase::Move, 300.0, 20);
    run.app.handle_event(at(
        30,
        HostEventKind::Pointer(finger_event_of(1, PointerPhase::Down, 100.0, 300.0)),
    ));
    let moved = run.finger(PointerPhase::Move, 320.0, 40);
    let up = run.finger(PointerPhase::Up, 320.0, 50);
    assert_eq!(moved.outcome, EventOutcome::Handled);
    assert_eq!(up.settled(), Some(FIRST));
    assert_eq!(run.middle_at(3000), 400.0);
    assert!(run.is_still());
}

fn heard_by_leaf_when_the_host_cancels_mid_pan(
    root: fn(&Values) -> View<Action>,
) -> Vec<(PointerPhase, PointerId)> {
    HEARD_BY_LEAF.with_borrow_mut(Vec::clear);
    let mut run = started_with(root);
    run.finger(PointerPhase::Down, 200.0, 0);
    run.finger(PointerPhase::Move, 220.0, 20);
    run.finger(PointerPhase::Move, 260.0, 30);
    let cancelled = run.finger(PointerPhase::Cancel, 260.0, 40);
    assert_eq!(cancelled.settled(), Some(MIDDLE));
    let heard = heard_by_leaf();
    assert_eq!(run.middle_at(3000), 0.0);
    assert!(run.is_still());
    run.finger(PointerPhase::Down, 200.0, 3000);
    let again = run.finger(PointerPhase::Move, 240.0, 3010);
    assert!(again.pan_started());
    heard
}

#[test]
fn a_hosts_cancel_mid_pan_over_a_pane_that_takes_the_pointer_settles_the_panes() {
    let heard = heard_by_leaf_when_the_host_cancels_mid_pan(panes_taking_the_pointer_over_a_leaf);
    assert_eq!(heard, []);
}

#[test]
fn a_hosts_cancel_mid_pan_over_a_leaf_settles_the_panes_and_cancels_the_leaf_s_hold_only_once() {
    let heard = heard_by_leaf_when_the_host_cancels_mid_pan(panes_taking_no_pointer_over_a_leaf);
    assert_eq!(
        heard,
        [
            (PointerPhase::Down, PointerId(0)),
            (PointerPhase::Cancel, PointerId(0))
        ]
    );
}

fn panes_with_a_pointer_taking_leaf(values: &Values) -> View<Action> {
    panes_with(values, pointer_taking_leaf_content)
}

impl Run {
    fn send_finger_of(&mut self, pointer_id: u64, phase: PointerPhase, x: f32, millis: u64) {
        self.app.handle_event(at(
            millis,
            HostEventKind::Pointer(finger_event_of(pointer_id, phase, x, 300.0)),
        ));
    }
}

#[test]
fn a_pan_from_a_leaf_that_takes_the_finger_s_press_pans_the_panes_and_cancels_the_leaf_s_hold() {
    HEARD_BY_LEAF.with_borrow_mut(Vec::clear);
    let mut run = started_with(panes_with_a_pointer_taking_leaf);
    let pressed = run.finger(PointerPhase::Down, 200.0, 0);
    run.finger(PointerPhase::Move, 210.0, 10);
    run.finger(PointerPhase::Move, 220.0, 20);
    run.finger(PointerPhase::Move, 260.0, 30);
    run.finger(PointerPhase::Up, 260.0, 40);
    assert_eq!(pressed.outcome, EventOutcome::Handled);
    assert_eq!(
        heard_by_leaf(),
        [
            (PointerPhase::Down, PointerId(0)),
            (PointerPhase::Move, PointerId(0)),
            (PointerPhase::Cancel, PointerId(0))
        ]
    );
    assert_eq!(run.middle_at(40), 40.0);
}

#[test]
fn a_pan_cancels_a_leaf_s_hold_of_another_finger() {
    HEARD_BY_LEAF.with_borrow_mut(Vec::clear);
    let mut run = started_with(panes_with_a_pointer_taking_leaf);
    run.send_finger_of(1, PointerPhase::Down, 200.0, 0);
    run.send_finger_of(2, PointerPhase::Down, 100.0, 5);
    run.send_finger_of(1, PointerPhase::Move, 210.0, 10);
    run.send_finger_of(1, PointerPhase::Move, 220.0, 20);
    run.send_finger_of(2, PointerPhase::Up, 100.0, 30);
    assert_eq!(
        heard_by_leaf(),
        [
            (PointerPhase::Down, PointerId(1)),
            (PointerPhase::Down, PointerId(2)),
            (PointerPhase::Cancel, PointerId(2))
        ]
    );
}

fn slider_content(_: ()) -> View<Action> {
    slider(
        "slider",
        "Amount",
        Reactive::new("amount", 50_i64),
        SliderAmounts {
            least: 0,
            most: 100,
            step: 1,
            default: 0,
        },
        SliderEvents {
            words: |amount| amount.to_string(),
            changed: |_| Action::Pressed,
        },
    )
    .style(Style {
        width: Length::Fill,
        height: Length::Fill,
        ..Style::COLUMN
    })
}

fn panes_with_a_slider(values: &Values) -> View<Action> {
    panes_with(values, slider_content)
}

#[test]
fn a_finger_that_drags_a_slider_sideways_pans_no_panes() {
    let mut run = started_with(panes_with_a_slider);
    run.finger(PointerPhase::Down, 200.0, 0);
    let first = run.finger(PointerPhase::Move, 240.0, 10);
    let second = run.finger(PointerPhase::Move, 280.0, 20);
    assert!(!first.pan_started() && !second.pan_started());
    assert_eq!(run.middle_at(20), 0.0);
    assert_eq!(run.model.borrow().presses, 2);
}

fn platform_starts_dragging_the_selection(run: &mut Run, millis: u64) -> FingerHeard {
    let outcome = run
        .app
        .handle_event(at(millis, HostEventKind::PlatformSelectionDragStarted));
    let sent = std::mem::take(&mut run.model.borrow_mut().sent);
    FingerHeard { outcome, sent }
}

#[test]
fn a_finger_that_moved_sideways_before_the_platform_drags_the_selection_with_it_never_pans() {
    let mut run = started();
    run.finger(PointerPhase::Down, 200.0, 0);
    run.finger(PointerPhase::Move, 210.0, 10);
    platform_starts_dragging_the_selection(&mut run, 15);
    let moved = run.finger(PointerPhase::Move, 300.0, 20);
    assert!(!moved.pan_started());
    assert_eq!(moved.outcome, EventOutcome::Ignored);
    assert_eq!(run.middle_at(20), 0.0);
}

#[test]
fn panes_a_finger_pans_past_halfway_go_back_where_the_pan_began_once_the_platform_drags_the_selection()
 {
    let mut run = started();
    run.finger(PointerPhase::Down, 50.0, 0);
    run.finger(PointerPhase::Move, 62.0, 10);
    run.finger(PointerPhase::Move, 362.0, 20);
    assert_eq!(run.middle_at(20), 300.0);
    let let_go = platform_starts_dragging_the_selection(&mut run, 30);
    assert_eq!(let_go.settled(), Some(MIDDLE));
    let moved = run.finger(PointerPhase::Move, 390.0, 40);
    assert_eq!(moved.outcome, EventOutcome::Ignored);
    assert_eq!(run.middle_at(3000), 0.0);
}

#[test]
fn a_touch_that_starts_on_a_selection_handle_never_pans() {
    let mut run = started_with(|values| panes_with(values, selection_handle_content));
    run.finger(PointerPhase::Down, 200.0, 0);
    let moved = run.finger(PointerPhase::Move, 300.0, 20);
    assert!(!moved.pan_started());
    assert_eq!(run.middle_at(20), 0.0);
}
