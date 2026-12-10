use std::cell::RefCell;
use std::rc::Rc;

use drawing::{Colour, DisplayItem, DisplayList};
use geometry::{Point, Rect, Size};
use host_contract::{
    App, EventOutcome, Haptics, HostEventKind, HostRequest, HostTime, PointerEvent, PointerPhase,
};
use interface_kit::{
    DrawContext, KitApp, KitParts, Leaf, LeafContext, LeafSharedState, View, column, leaf,
};
use reactive_values::{Reactive, set_time_limit_clock};

use crate::support::{mouse, mouse_at};
use crate::view_tree::logged_app::{
    Log, Logged, Model, Values, letter, press_key, started, started_keeping_the_last_frame_when,
};
use crate::view_tree::{at, frame_at, never_kept, sized, state, stopped_clock};

fn draw_a_mark_once_logged(log: &Log, _: &DrawContext, display_list: &mut DisplayList) {
    if !log.is_empty() {
        display_list.push(DisplayItem::FillRect {
            rect: Rect::new(Point::new(0.0, 0.0), Size::new(1.0, 1.0)),
            colour: Colour::opaque(200, 0, 0),
        });
    }
}

fn log_drawn(values: &Values) -> View<Logged> {
    column(())
        .named("log drawn")
        .style(sized(10.0, 10.0))
        .draw_from(values.log, draw_a_mark_once_logged)
}

fn log_read_by_no_view(_: &Values) -> View<Logged> {
    column(()).named("root")
}

fn requests_of(app: &mut KitApp<Model, Values, Logged>) -> Vec<HostRequest> {
    let mut requests = Vec::new();
    app.drain_requests(&mut requests);
    requests
}

fn requests_after_logging(root: fn(&Values) -> View<Logged>) -> Vec<HostRequest> {
    let mut app = started(root, Haptics::NotPlayed);
    let _requests_of_the_start = requests_of(&mut app);

    press_key(&mut app, 10, letter("n"));

    requests_of(&mut app)
}

#[test]
fn a_changed_value_that_no_view_reads_asks_for_no_frame() {
    assert_eq!(requests_after_logging(log_read_by_no_view), Vec::new());
}

#[test]
fn a_changed_value_that_a_view_reads_asks_for_a_frame() {
    assert_eq!(requests_after_logging(log_drawn), vec![HostRequest::Frame]);
}

const MARK: [(Rect, Colour); 1] = [(
    Rect::new(Point::new(0.0, 0.0), Size::new(1.0, 1.0)),
    Colour::opaque(200, 0, 0),
)];

fn fills_of(display_list: &DisplayList) -> Vec<(Rect, Colour)> {
    display_list
        .items()
        .iter()
        .flat_map(|item| match item {
            DisplayItem::FillRect { rect, colour } => vec![(*rect, *colour)],
            DisplayItem::Group(group) => fills_of(&group.items),
            _ => Vec::new(),
        })
        .collect()
}

const fn kept_at_one_entry(model: &Model) -> bool {
    model.log.len() == 1
}

#[test]
fn the_last_frame_is_handed_out_again_while_the_app_keeps_it() {
    let mut app =
        started_keeping_the_last_frame_when(log_drawn, Haptics::NotPlayed, kept_at_one_entry);
    let first = app.draw_frame(frame_at(10));

    press_key(&mut app, 20, letter("n"));
    let kept = app.draw_frame(frame_at(30));
    press_key(&mut app, 40, letter("n"));
    let drawn = app.draw_frame(frame_at(50));

    assert_eq!(fills_of(&first.display_list), Vec::new());
    assert_eq!(kept, first);
    assert_eq!(fills_of(&drawn.display_list), MARK);
}

#[test]
fn an_event_that_no_view_takes_is_ignored() {
    let mut app = started(log_read_by_no_view, Haptics::NotPlayed);

    let outcome = app.handle_event(at(
        10,
        HostEventKind::Pointer(mouse(PointerPhase::Move, 50.0, 50.0)),
    ));

    assert_eq!(outcome, EventOutcome::Ignored);
}

type PressCount = Rc<RefCell<u32>>;

#[derive(Clone, Copy)]
struct PressValues {
    presses: Reactive<u32>,
    shared: LeafSharedState<u32>,
}

struct PressCounter(PressCount);

impl Leaf<()> for PressCounter {
    fn measure(&self) -> Size {
        Size::new(100.0, 60.0)
    }

    fn draw(&self, _: &DrawContext, _: &mut DisplayList) {}

    fn takes_pointer(&self) -> bool {
        true
    }

    fn pointer(&self, _: &PointerEvent, _: HostTime, _: &mut LeafContext<'_, ()>) -> EventOutcome {
        *self.0.borrow_mut() += 1;
        EventOutcome::Handled
    }
}

fn draw_a_mark_once_pressed(presses: u32, display_list: &mut DisplayList) {
    if presses > 0 {
        display_list.push(DisplayItem::FillRect {
            rect: Rect::new(Point::new(0.0, 0.0), Size::new(1.0, 1.0)),
            colour: Colour::opaque(200, 0, 0),
        });
    }
}

fn presses_drawn_beside_their_counter(values: &PressValues) -> View<()> {
    column((
        leaf("press counter", PressCounter(values.shared.get())),
        column(()).style(sized(10.0, 10.0)).draw_from(
            values.presses,
            |presses, _, display_list| {
                draw_a_mark_once_pressed(*presses, display_list);
            },
        ),
    ))
}

#[test]
fn a_value_that_a_leaf_changed_by_itself_asks_for_a_frame_that_shows_it() {
    set_time_limit_clock(stopped_clock);
    let mut app = crate::support::kit_app_offered_its_thread_s_working_time(KitParts {
        model: PressCount::default(),
        make_values: |count| PressValues {
            presses: Reactive::new("presses", 0),
            shared: LeafSharedState::new("shared", Rc::clone(count)),
        },
        stamp_values: |count, values| values.presses.set(*count.borrow()),
        root: presses_drawn_beside_their_counter,
        apply: |count, ()| count,
        other_events: |_, _| None,
        keeps_last_frame: never_kept,
    });
    app.handle_event(at(
        0,
        HostEventKind::Started(state(Size::new(100.0, 100.0), 1.0)),
    ));
    app.draw_frame(frame_at(0));
    app.drain_requests(&mut Vec::new());

    mouse_at(&mut app, 10, PointerPhase::Down, 50.0, 30.0);
    let mut requests = Vec::new();
    app.drain_requests(&mut requests);
    let frame = app.draw_frame(frame_at(20));

    assert_eq!(requests, vec![HostRequest::Frame]);
    assert_eq!(fills_of(&frame.display_list), MARK);
}
