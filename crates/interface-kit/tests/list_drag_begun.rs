use std::cell::Cell;
use std::rc::Rc;

use geometry::{Point, Size, Vector};
use host_contract::{
    App, HostEvent, HostEventKind, Modifiers, PointerPhase, ScrollDelta, ScrollEvent, ScrollPhase,
    ScrollerMotion, ScrollerName, Scrolling,
};
use interface_kit::{ControlSizes, KitApp, KitParts, ListLook, ListRows, View, column, list};
use reactive_values::{Reactive, set_time_limit_clock};

use crate::support::{finger_event_of, kit_app_offered_its_thread_s_working_time};
use crate::view_tree::{at, frame_at, never_kept, state, stopped_clock};

const ROWS: ScrollerName = ScrollerName("rows");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Told {
    DragBegun,
}

fn forty_rows(rows: &Reactive<Vec<u64>>) -> View<Told> {
    list(
        "rows",
        *rows,
        ListRows {
            key_of: |row| *row,
            props: Size::new(0.0, 0.0),
            set_up: |_, _, _| column(()),
            on_press: None,
            on_menu: None,
        },
        ListLook {
            scroller: ROWS,
            room_above: 0.0,
            room_below: 0.0,
            sizes: ControlSizes::FINGER,
        },
    )
    .on_drag_begun(Told::DragBegun)
}

struct Run {
    app: KitApp<Rc<Cell<u32>>, Reactive<Vec<u64>>, Told>,
    drags_told: Rc<Cell<u32>>,
    millis: u64,
}

impl Run {
    fn on_a_host_scrolling_by(scrolling: Scrolling) -> Self {
        set_time_limit_clock(stopped_clock);
        let drags_told = Rc::new(Cell::new(0));
        let mut app = kit_app_offered_its_thread_s_working_time(KitParts {
            model: Rc::clone(&drags_told),
            make_values: |_: &Rc<Cell<u32>>| Reactive::new("rows", (1..=40).collect()),
            stamp_values: |_, _| {},
            root: forty_rows,
            apply: |drags_told: Rc<Cell<u32>>, Told::DragBegun| {
                drags_told.set(drags_told.get() + 1);
                drags_told
            },
            other_events: |_, _: &HostEvent| None,
            keeps_last_frame: never_kept,
        });
        let mut host_state = state(Size::new(260.0, 300.0), 1.0);
        host_state.abilities.scrolling = scrolling;
        app.handle_event(at(0, HostEventKind::Started(host_state)));
        app.draw_frame(frame_at(0));
        app.drain_requests(&mut Vec::new());
        Self {
            app,
            drags_told,
            millis: 0,
        }
    }

    fn drags_told_after(&mut self, event: HostEventKind) -> u32 {
        self.millis += 10;
        self.app.handle_event(at(self.millis, event));
        self.drags_told.get()
    }

    fn after_scroller_moves(&mut self, scroller_offset: f64, motion: ScrollerMotion) -> u32 {
        self.drags_told_after(HostEventKind::ScrollerMoved {
            scroller: ROWS,
            scroller_offset,
            motion,
        })
    }

    fn after_finger(&mut self, phase: PointerPhase, y: f32) -> u32 {
        self.drags_told_after(HostEventKind::Pointer(finger_event_of(1, phase, 100.0, y)))
    }

    fn after_scroll(&mut self, phase: ScrollPhase, delta: ScrollDelta) -> u32 {
        self.drags_told_after(HostEventKind::Scroll(ScrollEvent {
            position: Point::new(100.0, 200.0),
            delta,
            phase,
            modifiers: Modifiers::NONE,
        }))
    }
}

#[test]
fn a_list_the_kit_scrolls_tells_once_of_a_trackpad_s_drag_and_not_of_a_wheel_s_click() {
    let mut run = Run::on_a_host_scrolling_by(Scrolling::AppMomentum);
    let pixels = |y| ScrollDelta::Pixels(Vector::new(0.0, y));
    let line = ScrollDelta::Lines(Vector::new(0.0, 1.0));
    assert_eq!(run.after_scroll(ScrollPhase::Wheel, line), 0);
    assert_eq!(run.after_scroll(ScrollPhase::FingerStart, pixels(0.0)), 0);
    assert_eq!(run.after_scroll(ScrollPhase::FingerMove, pixels(20.0)), 1);
    assert_eq!(run.after_scroll(ScrollPhase::FingerMove, pixels(20.0)), 1);
    assert_eq!(run.after_scroll(ScrollPhase::FingerEnd, pixels(0.0)), 1);
}

#[test]
fn a_list_on_a_host_with_scrollers_tells_once_of_each_drag_and_not_of_momentum_or_a_settled_move() {
    let mut run = Run::on_a_host_scrolling_by(Scrolling::HostScroller);
    assert_eq!(run.after_scroller_moves(5.0, ScrollerMotion::Settled), 0);
    assert_eq!(run.after_scroller_moves(20.0, ScrollerMotion::Dragging), 1);
    assert_eq!(run.after_scroller_moves(40.0, ScrollerMotion::Dragging), 1);
    assert_eq!(
        run.after_scroller_moves(60.0, ScrollerMotion::Decelerating),
        1
    );
    assert_eq!(run.after_scroller_moves(70.0, ScrollerMotion::Dragging), 2);
    assert_eq!(run.after_scroller_moves(70.0, ScrollerMotion::Settled), 2);
}

#[test]
fn a_list_the_kit_scrolls_tells_once_of_a_finger_s_drag_and_not_of_a_tap() {
    let mut run = Run::on_a_host_scrolling_by(Scrolling::AppMomentum);
    assert_eq!(run.after_finger(PointerPhase::Down, 200.0), 0);
    assert_eq!(run.after_finger(PointerPhase::Up, 200.0), 0);
    assert_eq!(run.after_finger(PointerPhase::Down, 200.0), 0);
    assert_eq!(run.after_finger(PointerPhase::Move, 150.0), 1);
    assert_eq!(run.after_finger(PointerPhase::Move, 100.0), 1);
    assert_eq!(run.after_finger(PointerPhase::Up, 100.0), 1);
}
