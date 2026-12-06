use std::cell::RefCell;
use std::thread;

use drawing::{Colour, DisplayList};
use geometry::{Insets, Point, Rect, Size, Vector};
use host_contract::{
    App, EventOutcome, HitKind, HostEvent, HostEventKind, HostRequest, Modifiers, PointerPhase,
    ScrollAxis, ScrollBar, ScrollDelta, ScrollEvent, ScrollPhase, Scroller, ScrollerMove,
    ScrollerName,
};
use interface_kit::{
    ControlDescription, ControlDescriptions, ControlId, ControlStates, DescribesControls,
    DrawContext, Placing, Role, Style, View, WrappedControl, button, column, row, wrapped,
};
use reactive_values::{Readable, WorkRequest, WorkerState, derived, worker_on};

use crate::view_tree::{
    Action, BUTTON_STYLE, Values, at, drawn_fills, frame_at, pointer_at, rect, sized, started_app,
    state,
};

thread_local! {
    static WRAPPED_POINTS: RefCell<Vec<Point>> = const { RefCell::new(Vec::new()) };
}

struct PointerTaker;

impl WrappedControl for PointerTaker {
    fn handle_event(&mut self, event: &HostEvent) -> Option<EventOutcome> {
        let point = match &event.kind {
            HostEventKind::Pointer(pointer) => pointer.position,
            HostEventKind::Scroll(scroll) => scroll.position,
            _ => return None,
        };
        WRAPPED_POINTS.with_borrow_mut(|points| points.push(point));
        Some(EventOutcome::Handled)
    }

    fn draw(&mut self, _: &mut DisplayList) {}

    fn hit_kind(&self, point: Point) -> HitKind {
        if point.x < 10.0 && point.y < 10.0 {
            HitKind::Text
        } else {
            HitKind::Control
        }
    }

    fn drain_requests(&mut self, _: &mut Vec<HostRequest>) {}
}

fn button_beside_wrapped(_: &Values) -> View<Action> {
    row((
        button("Outer")
            .named("outer button")
            .style(BUTTON_STYLE)
            .on_press(Action::PressedOuter),
        wrapped("taker", PointerTaker),
    ))
    .style(Style {
        padding: Insets::new(20.0, 20.0, 20.0, 20.0),
        ..Style::ROW
    })
}

#[test]
fn a_wrapped_control_is_given_points_in_its_own_view_s_coordinates() {
    let mut app = started_app(button_beside_wrapped, Size::new(300.0, 100.0), 1.0);
    app.draw_frame(frame_at(0));

    pointer_at(&mut app, 10, PointerPhase::Move, 85.0, 25.0);

    assert_eq!(
        WRAPPED_POINTS.with_borrow(Clone::clone),
        vec![Point::new(5.0, 5.0)]
    );
    assert_eq!(app.hit_kind(Point::new(85.0, 25.0)), HitKind::Text);
    assert_eq!(app.hit_kind(Point::new(95.0, 35.0)), HitKind::Control);
}

#[test]
fn a_view_is_no_longer_hovered_once_the_pointer_moves_onto_a_wrapped_control_that_takes_it() {
    let mut app = started_app(button_beside_wrapped, Size::new(300.0, 100.0), 1.0);
    app.draw_frame(frame_at(0));
    pointer_at(&mut app, 10, PointerPhase::Move, 30.0, 30.0);
    let hovered = app.draw_frame(frame_at(20));

    pointer_at(&mut app, 30, PointerPhase::Move, 150.0, 30.0);
    let left = app.draw_frame(frame_at(40));

    assert_eq!(drawn_fills(&hovered)[0].0, Colour::opaque(241, 240, 237));
    assert_eq!(
        drawn_fills(&left)[0].0,
        Colour {
            red: 255,
            green: 254,
            blue: 252,
            alpha: 235,
        }
    );
}

thread_local! {
    static RECORDED_EVENTS: RefCell<Vec<(&'static str, &'static str)>> = const { RefCell::new(Vec::new()) };
}

struct Recorder {
    name: &'static str,
    requests: Vec<HostRequest>,
}

const fn event_name(kind: &HostEventKind) -> &'static str {
    match kind {
        HostEventKind::StateChanged(_) => "state changed",
        HostEventKind::Pointer(_) => "pointer",
        _ => "other",
    }
}

impl WrappedControl for Recorder {
    fn handle_event(&mut self, event: &HostEvent) -> Option<EventOutcome> {
        RECORDED_EVENTS.with_borrow_mut(|events| events.push((self.name, event_name(&event.kind))));
        if matches!(event.kind, HostEventKind::StateChanged(_)) {
            self.requests.push(HostRequest::Frame);
        }
        Some(EventOutcome::Handled)
    }

    fn draw(&mut self, _: &mut DisplayList) {}

    fn hit_kind(&self, _: Point) -> HitKind {
        HitKind::Background
    }

    fn drain_requests(&mut self, requests: &mut Vec<HostRequest>) {
        requests.append(&mut self.requests);
    }

    fn describe(&self, descriptions: &mut ControlDescriptions) {
        descriptions.push(ControlDescription {
            id: ControlId {
                control: self.name,
                part: 0,
            },
            parent: None,
            role: Role::Button,
            label: String::from("Recorded"),
            value: None,
            rect: rect(0.0, 0.0, 10.0, 10.0),
            states: ControlStates::default(),
            place_in_set: None,
            problem: None,
        });
    }
}

const fn recorder(name: &'static str) -> Recorder {
    Recorder {
        name,
        requests: Vec::new(),
    }
}

fn two_recorders(_: &Values) -> View<Action> {
    row((
        wrapped("left", recorder("left")),
        wrapped("right", recorder("right")),
    ))
}

#[test]
fn an_event_about_the_app_reaches_every_wrapped_control_and_input_stops_at_the_topmost_that_takes_it()
 {
    let mut app = started_app(two_recorders, Size::new(200.0, 100.0), 1.0);
    app.draw_frame(frame_at(0));
    RECORDED_EVENTS.with_borrow_mut(Vec::clear);

    app.handle_event(at(
        10,
        HostEventKind::StateChanged(state(Size::new(200.0, 100.0), 1.0)),
    ));
    pointer_at(&mut app, 20, PointerPhase::Move, 10.0, 10.0);

    assert_eq!(
        RECORDED_EVENTS.with_borrow(Clone::clone),
        vec![
            ("right", "state changed"),
            ("left", "state changed"),
            ("right", "pointer"),
        ]
    );
}

#[test]
fn a_wrapped_control_asking_for_a_frame_with_the_kit_asks_the_host_once() {
    let mut app = started_app(two_recorders, Size::new(200.0, 100.0), 1.0);
    app.draw_frame(frame_at(0));
    app.drain_requests(&mut Vec::new());

    app.handle_event(at(
        10,
        HostEventKind::StateChanged(state(Size::new(200.0, 100.0), 1.0)),
    ));
    let mut requests = Vec::new();
    app.drain_requests(&mut requests);

    assert_eq!(requests, vec![HostRequest::Frame]);
}

fn padded_recorder(_: &Values) -> View<Action> {
    column((wrapped(
        "padded",
        Recorder {
            name: "padded",
            requests: vec![HostRequest::SetScroller(Scroller {
                name: ScrollerName("padded"),
                axis: ScrollAxis::Vertical,
                region: rect(0.0, 0.0, 10.0, 10.0),
                extent: 100.0,
                scroller_offset: 0.0,
                scroll_bar: ScrollBar::Hidden,
                moved: ScrollerMove::Jump,
            })],
        },
    ),))
    .style(Style {
        padding: Insets::new(20.0, 20.0, 20.0, 20.0),
        ..Style::COLUMN
    })
}

#[test]
fn a_wrapped_control_s_descriptions_and_scroller_regions_are_moved_into_the_app_area() {
    let mut app = started_app(padded_recorder, Size::new(200.0, 100.0), 1.0);
    app.draw_frame(frame_at(0));
    let mut requests = Vec::new();
    app.drain_requests(&mut requests);

    assert_eq!(
        app.control_descriptions().as_slice()[0].rect,
        rect(20.0, 20.0, 10.0, 10.0)
    );
    let regions: Vec<Rect> = requests
        .iter()
        .filter_map(|request| match request {
            HostRequest::SetScroller(scroller) => Some(scroller.region),
            _ => None,
        })
        .collect();
    assert_eq!(regions, vec![rect(20.0, 20.0, 10.0, 10.0)]);
}

fn recorder_over_button(_: &Values) -> View<Action> {
    column((
        button("Under")
            .style(BUTTON_STYLE)
            .on_press(Action::PressedInner),
        wrapped("over", recorder("over")).style(Style {
            placing: Placing::At(Point::new(0.0, 0.0)),
            ..sized(50.0, 50.0)
        }),
    ))
}

#[test]
fn a_wrapped_control_that_answers_the_background_leaves_the_hit_kind_to_the_view_under_it() {
    let mut app = started_app(recorder_over_button, Size::new(200.0, 200.0), 1.0);
    app.draw_frame(frame_at(0));

    assert_eq!(app.hit_kind(Point::new(10.0, 10.0)), HitKind::Control);
}

fn taker_at_a_quarter(_: &Values) -> View<Action> {
    column((wrapped("taker", PointerTaker).style(Style {
        placing: Placing::At(Point::new(25.25, 0.0)),
        ..sized(50.0, 50.0)
    }),))
}

#[test]
fn a_wrapped_control_is_given_points_from_the_place_it_was_drawn_at_and_scrolls_in_its_own_coordinates()
 {
    let mut app = started_app(taker_at_a_quarter, Size::new(200.0, 100.0), 2.0);
    app.draw_frame(frame_at(0));
    WRAPPED_POINTS.with_borrow_mut(Vec::clear);

    pointer_at(&mut app, 10, PointerPhase::Move, 25.5, 5.0);
    app.handle_event(at(
        20,
        HostEventKind::Scroll(ScrollEvent {
            delta: ScrollDelta::Pixels(Vector::new(0.0, 10.0)),
            phase: ScrollPhase::Wheel,
            position: Point::new(35.5, 15.0),
            modifiers: Modifiers::NONE,
        }),
    ));

    assert_eq!(
        WRAPPED_POINTS.with_borrow(Clone::clone),
        vec![Point::new(0.0, 5.0), Point::new(10.0, 15.0)]
    );
}

thread_local! {
    static WORK_REQUESTS: RefCell<Vec<WorkRequest<u32, u32>>> = const { RefCell::new(Vec::new()) };
}

const fn draw_nothing(_: &WorkerState<u32>, _: &DrawContext, _: &mut DisplayList) {}

fn counting(_: &Values) -> View<Action> {
    let count = worker_on(
        "count",
        || 4,
        |request| WORK_REQUESTS.with_borrow_mut(|requests| requests.push(request)),
    );
    let shown = derived("count shown", move || count.get());
    column(())
        .style(sized(10.0, 10.0))
        .draw_from(shown, draw_nothing)
}

#[test]
fn an_answer_taken_in_on_the_thread_s_wake_asks_for_a_frame() {
    let mut app = started_app(counting, Size::new(100.0, 100.0), 1.0);
    app.draw_frame(frame_at(0));
    app.drain_requests(&mut Vec::new());
    let request = WORK_REQUESTS.with_borrow_mut(|requests| requests.remove(0));
    thread::spawn(move || {
        let doubled = request.inputs() * 2;
        request.answer(doubled);
    })
    .join()
    .expect("the answering thread ends");

    app.handle_event(at(10, HostEventKind::WokenByThread));
    let mut requests = Vec::new();
    app.drain_requests(&mut requests);

    assert_eq!(requests, vec![HostRequest::Frame]);
}
