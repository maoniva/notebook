use std::cell::RefCell;
use std::rc::Rc;

use drawing::{Colour, DisplayItem, DisplayList, Group, Layer};
use geometry::{Point, Rect, Size, Vector};
use host_contract::{
    App, EventOutcome, Frame, HostEvent, HostEventKind, HostTime, PointerEvent, PointerKind,
    PointerPhase,
};
use interface_kit::{
    DescribesControls, DrawContext, KitApp, KitParts, Length, Pane, PanePlace, PanesPlace,
    PanesRoom, Role, Style, View, column, component, panes, panes_place,
};
use reactive_values::{CheckSwitch, Derived, Reactive, derived, set_check_switch};

use crate::support::pointer;
use crate::view_tree::{at, frame_at, never_kept, state};

mod fingers;
mod values_worked_out;

const SHARES: [f64; 3] = [1.0, 1.0, 0.6];
const FIRST: usize = 0;
const MIDDLE: usize = 1;
const LAST: usize = 2;

#[derive(Debug)]
enum Asked {
    Show(usize),
    JumpTo(usize),
    LayOut(PanesRoom),
    MayPan(bool),
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct PanesSent {
    pan_started: Option<(PointerEvent, HostTime)>,
    settled: Option<usize>,
    settled_at: Option<HostTime>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct FingerHeard {
    outcome: EventOutcome,
    sent: PanesSent,
}

impl FingerHeard {
    const fn pan_started(&self) -> bool {
        self.sent.pan_started.is_some()
    }

    const fn settled(&self) -> Option<usize> {
        self.sent.settled
    }
}

#[derive(Debug, Default)]
struct PanesUnderTest {
    panes: Option<PanesPlace>,
    first_pane_worked_out: Option<Derived<PanePlace>>,
    asked: Option<Asked>,
    may_pan: bool,
    sent: PanesSent,
    followed: Vec<(PointerPhase, HostTime)>,
    rows_pressed: Vec<u64>,
    row_menus: Vec<u64>,
    row_swipes: usize,
    presses: usize,
}

type Model = Rc<RefCell<PanesUnderTest>>;

#[derive(Clone, Copy, Debug)]
enum Action {
    Followed(PointerEvent, HostTime),
    PanStarted(PointerEvent, HostTime),
    Settled(usize, HostTime),
    Asked,
    RowPressed(u64),
    RowMenu(u64),
    RowSwiped,
    Pressed,
}

#[derive(Clone, Copy)]
struct Values {
    place: PanesPlace,
    may_pan: Reactive<bool>,
}

const fn room(width: f32) -> PanesRoom {
    PanesRoom {
        area: Size::new(width, 800.0),
        reduce_motion: false,
    }
}

fn make_values(model: &Model) -> Values {
    let place = panes_place("panes shift", &SHARES);
    place.rest_in(room(400.0), MIDDLE);
    let mut under_test = model.borrow_mut();
    under_test.panes = Some(place);
    under_test.first_pane_worked_out =
        Some(derived("first pane's place", move || place.places()[FIRST]));
    Values {
        place,
        may_pan: Reactive::new("panes may pan", under_test.may_pan),
    }
}

fn stamp_values(model: &Model, values: &Values) {
    let may_pan = model.borrow().may_pan;
    if values.may_pan.get_untracked_for_kit() != may_pan {
        values.may_pan.set(may_pan);
    }
}

fn apply(model: Model, action: Action) -> Model {
    {
        let mut under_test = model.borrow_mut();
        let asked = under_test.asked.take();
        let PanesUnderTest {
            panes,
            sent,
            may_pan,
            followed,
            rows_pressed,
            row_menus,
            row_swipes,
            presses,
            ..
        } = &mut *under_test;
        let panes = panes.expect("the panes are made at set-up");
        match (action, asked) {
            (Action::Followed(finger, time), _) => followed.push((finger.phase, time)),
            (Action::PanStarted(finger, time), _) => sent.pan_started = Some((finger, time)),
            (Action::Settled(pane, time), _) => {
                sent.settled = Some(pane);
                sent.settled_at = Some(time);
            }
            (Action::Asked, Some(Asked::Show(pane))) => panes.show(pane),
            (Action::Asked, Some(Asked::JumpTo(pane))) => panes.jump_to(pane),
            (Action::Asked, Some(Asked::LayOut(room))) => panes.lay_out(room),
            (Action::Asked, Some(Asked::MayPan(may))) => *may_pan = may,
            (Action::RowPressed(row), _) => rows_pressed.push(row),
            (Action::RowMenu(row), _) => row_menus.push(row),
            (Action::RowSwiped, _) => *row_swipes += 1,
            (Action::Pressed, _) => *presses += 1,
            (Action::Asked, None) => {}
        }
    }
    model
}

const fn other_events(_: &Model, event: &HostEvent) -> Option<Action> {
    match &event.kind {
        HostEventKind::Wake => Some(Action::Asked),
        _ => None,
    }
}

fn fill_pane(context: &DrawContext, display_list: &mut DisplayList) {
    display_list.push(DisplayItem::FillRect {
        rect: Rect::new(Point::new(0.0, 0.0), context.size()),
        colour: Colour::opaque(200, 200, 200),
    });
}

fn pane_content(_: ()) -> View<Action> {
    column(()).named("pane content").draw(fill_pane)
}

fn side_pane_content(label: &'static str) -> View<Action> {
    column((component("side", (), pane_content),))
        .named(label)
        .style(Style {
            width: Length::Fill,
            height: Length::Fill,
            ..Style::COLUMN
        })
        .describe(Role::Group, label.to_owned())
        .described_where_shown()
}

fn panes_with(values: &Values, middle: fn(()) -> View<Action>) -> View<Action> {
    panes(
        values.place,
        vec![
            Pane {
                name: "first pane",
                view: component("first", (), pane_content),
            },
            Pane {
                name: "middle pane",
                view: component("middle", (), middle),
            },
            Pane {
                name: "last pane",
                view: component("last", (), pane_content),
            },
        ],
    )
    .panned_by_finger(values.may_pan, Action::PanStarted, Action::Settled)
}

fn panes_under_test(values: &Values) -> View<Action> {
    panes_with(values, pane_content)
}

struct Run {
    app: KitApp<Model, Values, Action>,
    model: Model,
}

fn started() -> Run {
    started_with(panes_under_test)
}

fn described_panes_under_test(values: &Values) -> View<Action> {
    panes(
        values.place,
        vec![
            Pane {
                name: "first pane",
                view: component("first", "first described", side_pane_content),
            },
            Pane {
                name: "middle pane",
                view: component("middle", (), pane_content),
            },
            Pane {
                name: "last pane",
                view: component("last", "last described", side_pane_content),
            },
        ],
    )
    .panned_by_finger(values.may_pan, Action::PanStarted, Action::Settled)
}

fn two_panes_for_three_shares(values: &Values) -> View<Action> {
    panes(
        values.place,
        vec![
            Pane {
                name: "first pane",
                view: component("first", (), pane_content),
            },
            Pane {
                name: "middle pane",
                view: component("middle", (), pane_content),
            },
        ],
    )
}

#[test]
#[should_panic(expected = "a panes view has a pane for each of its place's shares")]
fn a_panes_view_with_fewer_panes_than_its_place_has_shares_panics() {
    started_with(two_panes_for_three_shares);
}

fn started_with(root: fn(&Values) -> View<Action>) -> Run {
    set_check_switch(CheckSwitch::On);
    let model: Model = Rc::new(RefCell::new(PanesUnderTest {
        may_pan: true,
        ..PanesUnderTest::default()
    }));
    let mut app = crate::support::kit_app_offered_its_thread_s_working_time(KitParts {
        model: Rc::clone(&model),
        make_values,
        stamp_values,
        root,
        apply,
        other_events,
        keeps_last_frame: never_kept,
    });
    app.handle_event(at(
        0,
        HostEventKind::Started(state(Size::new(400.0, 800.0), 1.0)),
    ));
    app.draw_frame(frame_at(0));
    Run { app, model }
}

impl Run {
    fn finger(&mut self, phase: PointerPhase, x: f32, millis: u64) -> FingerHeard {
        self.finger_at(phase, Point::new(x, 300.0), millis)
    }

    fn finger_at(&mut self, phase: PointerPhase, position: Point, millis: u64) -> FingerHeard {
        let event = pointer(PointerKind::Finger, phase, position.x, position.y);
        let outcome = self
            .app
            .handle_event(at(millis, HostEventKind::Pointer(event)));
        let sent = std::mem::take(&mut self.model.borrow_mut().sent);
        FingerHeard { outcome, sent }
    }

    fn ask(&mut self, asked: Asked, millis: u64) {
        self.model.borrow_mut().asked = Some(asked);
        self.app.handle_event(at(millis, HostEventKind::Wake));
    }

    fn places(&self) -> Vec<PanePlace> {
        self.model
            .borrow()
            .panes
            .map(PanesPlace::places)
            .unwrap_or_default()
    }

    fn middle_at(&mut self, millis: u64) -> f32 {
        self.app.draw_frame(frame_at(millis));
        (self.places()[MIDDLE].content.origin.x * 100.0).round() / 100.0
    }

    fn is_still(&self) -> bool {
        self.model.borrow().panes.is_some_and(PanesPlace::is_still)
    }
}

#[derive(Clone, Copy)]
struct FingerAt {
    x: f32,
    millis: u64,
}

const fn finger_at(x: f32, millis: u64) -> FingerAt {
    FingerAt { x, millis }
}

impl Run {
    fn drag(&mut self, from: FingerAt, to: FingerAt, step_millis: u64) {
        let steps = u16::try_from((to.millis - from.millis) / step_millis)
            .expect("a drag takes fewer steps than a u16 counts");
        let step_x = (to.x - from.x) / f32::from(steps);
        for step in 0..=steps {
            let x = step_x.mul_add(f32::from(step), from.x);
            self.finger(
                PointerPhase::Move,
                x,
                from.millis + u64::from(step) * step_millis,
            );
        }
    }
}

#[test]
fn a_moderate_swipe_of_240_a_second_to_120_changes_pane_as_its_momentum_would_carry_the_panes_past_halfway()
 {
    let mut run = started();
    run.finger(PointerPhase::Down, 100.0, 0);
    run.drag(finger_at(120.0, 10), finger_at(240.0, 510), 25);
    let up = run.finger(PointerPhase::Up, 240.0, 510);
    assert_eq!(up.settled(), Some(FIRST));
    assert_eq!(run.middle_at(5000), 400.0);
}

const fn rect(x: f32, width: f32) -> Rect {
    Rect::new(Point::new(x, 0.0), Size::new(width, 800.0))
}

const fn place(content: Rect, shown: Rect) -> PanePlace {
    PanePlace { content, shown }
}

#[test]
fn the_panes_start_on_the_middle_pane_with_one_pane_left_of_it_and_the_narrower_one_right() {
    let run = started();
    assert_eq!(
        run.places(),
        vec![
            place(rect(-400.0, 400.0), rect(0.0, 0.0)),
            place(rect(0.0, 400.0), rect(0.0, 400.0)),
            place(rect(400.0, 240.0), rect(400.0, 0.0)),
        ]
    );
}

#[test]
fn a_pan_starts_once_the_finger_moves_twelve_sideways_and_the_panes_follow_it_from_there() {
    let mut run = started();
    run.finger(PointerPhase::Down, 200.0, 0);
    let short = run.finger(PointerPhase::Move, 210.0, 10);
    let started = run.finger(PointerPhase::Move, 220.0, 20);
    assert_eq!((short.pan_started(), started.pan_started()), (false, true));
    assert_eq!(run.middle_at(20), 0.0);
    run.finger(PointerPhase::Move, 320.0, 40);
    let places = run.places();
    assert_eq!(places[FIRST].shown, rect(0.0, 100.0));
    assert_eq!(places[MIDDLE].content, rect(100.0, 400.0));
}

#[test]
fn a_slow_pan_let_go_goes_to_the_nearest_resting_place_on_the_settle() {
    let mut run = started();
    run.finger(PointerPhase::Down, 200.0, 0);
    run.finger(PointerPhase::Move, 220.0, 20);
    run.finger(PointerPhase::Move, 320.0, 40);
    run.finger(PointerPhase::Move, 320.0, 300);
    let up = run.finger(PointerPhase::Up, 320.0, 300);
    assert_eq!(up.settled(), Some(MIDDLE));
    assert_eq!(run.middle_at(350), 77.25);
    assert!(!run.is_still());
    assert_eq!(run.middle_at(1300), 0.0);
    assert!(run.is_still());
}

#[test]
fn a_flick_goes_on_to_the_next_resting_place_at_the_fingers_speed() {
    let mut run = started();
    run.finger(PointerPhase::Down, 100.0, 0);
    run.finger(PointerPhase::Move, 120.0, 10);
    run.finger(PointerPhase::Move, 170.0, 30);
    run.finger(PointerPhase::Move, 230.0, 50);
    let up = run.finger(PointerPhase::Up, 230.0, 50);
    assert_eq!(up.settled(), Some(FIRST));
    assert_eq!(run.middle_at(100), 231.88);
}

#[test]
fn a_flick_faster_than_the_settle_would_carry_the_panes_does_not_shoot_past_its_goal() {
    let mut run = started();
    run.finger(PointerPhase::Down, 100.0, 0);
    run.finger(PointerPhase::Move, 120.0, 10);
    run.finger(PointerPhase::Move, 140.0, 20);
    run.finger(PointerPhase::Move, 240.0, 30);
    run.finger(PointerPhase::Up, 240.0, 30);
    let middles: Vec<f32> = [50, 60, 90, 150, 400]
        .into_iter()
        .map(|millis| run.middle_at(millis))
        .collect();
    assert_eq!(middles, [217.6, 252.78, 322.59, 378.6, 399.9]);
}

#[test]
fn a_pan_from_the_left_pane_goes_no_further_than_the_middle_one() {
    let mut run = started();
    run.ask(Asked::Show(FIRST), 0);
    assert_eq!(run.middle_at(2000), 400.0);
    run.finger(PointerPhase::Down, 300.0, 2000);
    run.finger(PointerPhase::Move, 320.0, 2010);
    assert_eq!(run.middle_at(2010), 400.0);
    run.finger(PointerPhase::Move, -300.0, 2100);
    assert_eq!(run.middle_at(2100), 0.0);
}

#[test]
fn a_pan_from_the_narrower_pane_goes_no_further_than_the_middle_one() {
    let mut run = started();
    run.ask(Asked::Show(LAST), 0);
    assert_eq!(run.middle_at(2000), -240.0);
    let places = run.places();
    assert_eq!(places[LAST].shown, rect(160.0, 240.0));
    assert_eq!(places[MIDDLE].content, rect(-240.0, 400.0));
    run.finger(PointerPhase::Down, 100.0, 2000);
    run.finger(PointerPhase::Move, 80.0, 2010);
    run.finger(PointerPhase::Move, 0.0, 2100);
    assert_eq!(run.middle_at(2100), -240.0);
    run.finger(PointerPhase::Move, 500.0, 2200);
    assert_eq!(run.middle_at(2200), 0.0);
}

#[test]
fn a_flick_against_the_end_of_its_reach_settles_there_from_rest() {
    let mut run = started();
    run.ask(Asked::Show(LAST), 0);
    run.middle_at(2000);
    run.finger(PointerPhase::Down, 100.0, 2000);
    run.finger(PointerPhase::Move, 80.0, 2010);
    run.finger(PointerPhase::Move, 40.0, 2020);
    let up = run.finger(PointerPhase::Up, 40.0, 2020);
    assert_eq!(up.settled(), Some(LAST));
    assert_eq!(run.middle_at(2030), -240.0);
    assert!(run.is_still());
}

#[test]
fn a_touch_while_the_panes_settle_holds_them_where_they_show_and_a_lift_without_a_pan_lets_them_settle_on()
 {
    let mut run = started();
    run.ask(Asked::Show(FIRST), 0);
    assert_eq!(run.middle_at(50), 91.01);
    let down = run.finger(PointerPhase::Down, 200.0, 50);
    assert_eq!(down.outcome, EventOutcome::Ignored);
    assert_eq!(run.middle_at(200), 91.01);
    let up = run.finger(PointerPhase::Up, 200.0, 200);
    assert_eq!(up.settled(), None);
    assert_eq!(run.middle_at(250), 161.31);
    assert_eq!(run.middle_at(2000), 400.0);
}

#[test]
fn a_touch_that_may_not_pan_moves_nothing_however_far_it_goes() {
    let mut run = started();
    run.ask(Asked::MayPan(false), 0);
    run.finger(PointerPhase::Down, 200.0, 0);
    let moved = run.finger(PointerPhase::Move, 300.0, 20);
    assert_eq!(
        moved,
        FingerHeard {
            outcome: EventOutcome::Ignored,
            sent: PanesSent::default()
        }
    );
    assert_eq!(run.middle_at(20), 0.0);
}

#[test]
fn a_touch_that_goes_up_and_down_first_is_never_a_pan() {
    let mut run = started();
    run.finger(PointerPhase::Down, 200.0, 0);
    let upright = pointer(PointerKind::Finger, PointerPhase::Move, 205.0, 320.0);
    run.app
        .handle_event(at(10, HostEventKind::Pointer(upright)));
    let moved = run.finger(PointerPhase::Move, 300.0, 20);
    assert!(!moved.pan_started());
    assert_eq!(run.middle_at(20), 0.0);
}

#[test]
fn showing_a_pane_moves_the_panes_to_its_resting_place_on_the_settle() {
    let mut run = started();
    run.ask(Asked::Show(LAST), 0);
    assert_eq!(run.middle_at(50), -54.6);
    run.ask(Asked::Show(MIDDLE), 50);
    assert_eq!(run.middle_at(2000), 0.0);
}

#[test]
fn jumping_to_a_pane_puts_the_panes_there_at_once() {
    let mut run = started();
    run.ask(Asked::JumpTo(FIRST), 0);
    assert_eq!(run.middle_at(0), 400.0);
    assert!(run.is_still());
}

#[test]
fn a_new_width_puts_the_panes_at_their_resting_place_at_once() {
    let mut run = started();
    run.ask(Asked::Show(LAST), 0);
    run.ask(Asked::LayOut(room(500.0)), 30);
    assert_eq!(run.middle_at(30), -300.0);
    assert_eq!(run.places()[LAST].content, rect(200.0, 300.0));
}

#[test]
fn with_less_motion_a_pane_shows_at_once() {
    let mut run = started();
    run.ask(
        Asked::LayOut(PanesRoom {
            reduce_motion: true,
            ..room(400.0)
        }),
        0,
    );
    run.ask(Asked::Show(FIRST), 0);
    assert_eq!(run.middle_at(0), 400.0);
}

fn gather_layers(items: &DisplayList, layers: &mut Vec<(Vector, Layer)>) {
    for item in items.items() {
        if let DisplayItem::Group(Group {
            offset,
            layer,
            items,
            ..
        }) = item
        {
            if let Some(layer) = layer {
                layers.push((*offset, *layer));
            }
            gather_layers(items, layers);
        }
    }
}

fn pane_layers(frame: &Frame) -> Vec<(f32, u64, u64)> {
    let mut layers = Vec::new();
    gather_layers(&frame.display_list, &mut layers);
    layers
        .into_iter()
        .skip(1)
        .map(|(offset, layer)| (offset.x, layer.key, layer.content_number))
        .collect()
}

fn frame(run: &mut Run, millis: u64) -> Frame {
    run.app.draw_frame(frame_at(millis))
}

#[test]
fn a_pan_moves_only_the_panes_group_offsets_keeping_their_keys_and_drawing_nothing_again_but_a_pane_coming_into_sight()
 {
    let mut run = started();
    let before = pane_layers(&frame(&mut run, 10));
    run.finger(PointerPhase::Down, 200.0, 20);
    run.finger(PointerPhase::Move, 220.0, 30);
    run.finger(PointerPhase::Move, 320.0, 40);
    let into_sight = pane_layers(&frame(&mut run, 40));
    let drawn_into_sight = run.app.drawn_again().to_vec();
    run.finger(PointerPhase::Move, 340.0, 50);
    let panned = pane_layers(&frame(&mut run, 50));
    let drawn_while_panned = run.app.drawn_again().to_vec();
    run.finger(PointerPhase::Up, 340.0, 300);
    let settling = pane_layers(&frame(&mut run, 350));
    let drawn_while_settling = run.app.drawn_again().to_vec();

    let keys = |layers: &[(f32, u64, u64)]| -> Vec<u64> {
        layers.iter().map(|(_, key, _)| *key).collect()
    };
    let numbers = |layers: &[(f32, u64, u64)]| -> Vec<u64> {
        layers.iter().map(|(_, _, number)| *number).collect()
    };
    let offsets =
        |layers: &[(f32, u64, u64)]| -> Vec<f32> { layers.iter().map(|(x, ..)| *x).collect() };
    assert_eq!(keys(&into_sight), keys(&before));
    assert_eq!(keys(&panned), keys(&before));
    assert_eq!(keys(&settling), keys(&before));
    assert_eq!(numbers(&panned), numbers(&into_sight));
    assert_eq!(numbers(&settling), numbers(&into_sight));
    assert_eq!(offsets(&before), [-400.0, 0.0, 400.0]);
    assert_eq!(offsets(&into_sight), [-300.0, 100.0, 500.0]);
    assert_eq!(offsets(&panned), [-280.0, 120.0, 520.0]);
    assert_eq!(offsets(&settling), [-307.0, 93.0, 493.0]);
    assert_eq!(drawn_into_sight, ["first pane"]);
    assert_eq!(drawn_while_panned, Vec::<String>::new());
    assert_eq!(drawn_while_settling, Vec::<String>::new());
}

#[test]
fn the_panes_ask_for_frames_only_while_they_move() {
    let mut run = started();
    run.ask(Asked::Show(FIRST), 0);
    run.app.draw_frame(frame_at(100));
    let mut requests = Vec::new();
    run.app.drain_requests(&mut requests);
    let moving = requests.contains(&host_contract::HostRequest::Frame);
    run.app.draw_frame(frame_at(5000));
    let mut requests = Vec::new();
    run.app.drain_requests(&mut requests);
    let resting = requests.contains(&host_contract::HostRequest::Frame);
    assert_eq!((moving, resting), (true, false));
}

#[test]
fn a_swipe_lifted_where_its_last_move_left_the_finger_keeps_the_swipes_speed() {
    let mut run = started();
    run.finger(PointerPhase::Down, 100.0, 0);
    run.drag(finger_at(120.0, 10), finger_at(200.0, 90), 10);
    let up = run.finger(PointerPhase::Up, 200.0, 98);
    assert_eq!(up.settled(), Some(FIRST));
    assert_eq!(run.middle_at(5000), 400.0);
}

#[test]
fn a_finger_resting_more_than_50_ms_before_it_lifts_lets_go_at_rest() {
    let mut run = started();
    run.finger(PointerPhase::Down, 100.0, 0);
    run.drag(finger_at(120.0, 10), finger_at(200.0, 90), 10);
    let up = run.finger(PointerPhase::Up, 200.0, 141);
    assert_eq!(up.settled(), Some(MIDDLE));
    assert_eq!(run.middle_at(5000), 0.0);
}

#[test]
fn a_slow_drag_of_100_a_second_short_of_halfway_springs_back() {
    let mut run = started();
    run.finger(PointerPhase::Down, 100.0, 0);
    run.drag(finger_at(120.0, 10), finger_at(220.0, 1010), 50);
    let up = run.finger(PointerPhase::Up, 220.0, 1010);
    assert_eq!(up.settled(), Some(MIDDLE));
    assert_eq!(run.middle_at(5000), 0.0);
}

#[test]
fn a_slow_drag_past_halfway_let_go_at_rest_changes_pane() {
    let mut run = started();
    run.finger(PointerPhase::Down, 100.0, 0);
    run.drag(finger_at(120.0, 10), finger_at(330.0, 2110), 50);
    let up = run.finger(PointerPhase::Up, 330.0, 2400);
    assert_eq!(up.settled(), Some(FIRST));
    assert_eq!(run.middle_at(5000), 400.0);
}

#[test]
fn a_slow_drag_past_halfway_flicked_back_returns_to_the_pane_it_began_on() {
    let mut run = started();
    run.finger(PointerPhase::Down, 100.0, 0);
    run.drag(finger_at(120.0, 10), finger_at(330.0, 2110), 50);
    run.drag(finger_at(330.0, 2110), finger_at(300.0, 2170), 10);
    let up = run.finger(PointerPhase::Up, 300.0, 2170);
    assert_eq!(up.settled(), Some(MIDDLE));
    assert_eq!(run.middle_at(5000), 0.0);
}

#[test]
fn a_fast_flick_from_the_left_pane_never_skips_the_middle_one() {
    let mut run = started();
    run.ask(Asked::JumpTo(FIRST), 0);
    run.finger(PointerPhase::Down, 380.0, 0);
    run.drag(finger_at(360.0, 10), finger_at(40.0, 50), 10);
    let up = run.finger(PointerPhase::Up, 40.0, 50);
    assert_eq!(up.settled(), Some(MIDDLE));
    assert_eq!(run.middle_at(2000), 0.0);
}

#[test]
fn a_flick_that_begins_while_the_panes_settle_goes_no_further_than_the_pane_next_to_where_it_began()
{
    let mut run = started();
    run.ask(Asked::JumpTo(FIRST), 0);
    run.finger(PointerPhase::Down, 100.0, 0);
    run.drag(finger_at(80.0, 10), finger_at(40.0, 30), 10);
    let first_flick = run.finger(PointerPhase::Up, 40.0, 30);
    assert_eq!(first_flick.settled(), Some(MIDDLE));
    assert_eq!(run.middle_at(40), 338.12);
    run.finger(PointerPhase::Down, 200.0, 40);
    run.drag(finger_at(180.0, 50), finger_at(100.0, 90), 10);
    let second_flick = run.finger(PointerPhase::Up, 100.0, 90);
    assert_eq!(second_flick.settled(), Some(MIDDLE));
    assert_eq!(run.middle_at(3000), 0.0);
}

#[test]
fn a_quick_flick_after_the_finger_held_still_mid_pan_is_measured_at_its_own_speed() {
    let mut run = started();
    run.finger(PointerPhase::Down, 100.0, 0);
    run.finger(PointerPhase::Move, 120.0, 10);
    run.drag(finger_at(130.0, 1000), finger_at(190.0, 1020), 10);
    let up = run.finger(PointerPhase::Up, 190.0, 1020);
    assert_eq!(up.settled(), Some(FIRST));
    assert_eq!(run.middle_at(3000), 400.0);
}

#[test]
fn a_fast_flick_from_the_narrower_pane_never_skips_the_middle_one() {
    let mut run = started();
    run.ask(Asked::JumpTo(LAST), 0);
    run.finger(PointerPhase::Down, 200.0, 0);
    run.drag(finger_at(220.0, 10), finger_at(560.0, 50), 10);
    let up = run.finger(PointerPhase::Up, 560.0, 50);
    assert_eq!(up.settled(), Some(MIDDLE));
    assert_eq!(run.middle_at(3000), 0.0);
}

#[test]
fn a_finger_resting_50_ms_before_it_lifts_keeps_its_speed() {
    let mut run = started();
    run.finger(PointerPhase::Down, 100.0, 0);
    run.drag(finger_at(120.0, 10), finger_at(200.0, 90), 10);
    let up = run.finger(PointerPhase::Up, 200.0, 140);
    assert_eq!(up.settled(), Some(FIRST));
    assert_eq!(run.middle_at(3000), 400.0);
}

#[test]
fn one_large_move_after_a_long_hold_is_measured_from_the_held_place() {
    let mut run = started();
    run.finger(PointerPhase::Down, 100.0, 0);
    run.finger(PointerPhase::Move, 120.0, 10);
    run.finger(PointerPhase::Move, 200.0, 1000);
    let up = run.finger(PointerPhase::Up, 200.0, 1000);
    assert_eq!(up.settled(), Some(MIDDLE));
    assert_eq!(run.middle_at(5000), 0.0);
}

fn described_side_panes(run: &Run) -> Vec<(&'static str, Rect)> {
    run.app
        .control_descriptions()
        .as_slice()
        .iter()
        .filter(|description| description.label.ends_with("described"))
        .map(|description| (description.id.control, description.rect))
        .collect()
}

#[test]
fn a_view_described_where_it_shows_is_described_at_the_part_that_shows_and_not_at_all_while_none_does()
 {
    let mut run = started_with(described_panes_under_test);
    run.middle_at(0);
    assert_eq!(described_side_panes(&run), []);
    run.ask(Asked::Show(LAST), 0);
    run.middle_at(50);
    assert_eq!(
        described_side_panes(&run),
        [("last described", rect(345.0, 55.0))]
    );
    run.middle_at(2000);
    assert_eq!(
        described_side_panes(&run),
        [("last described", rect(160.0, 240.0))]
    );
}
