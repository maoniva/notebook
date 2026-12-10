use std::cell::RefCell;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use drawing::DisplayList;
use geometry::Size;
use host_contract::{App, HostEvent, HostEventKind, HostRequest, ThreadWaker};
use interface_kit::{DrawContext, KitParts, View, column};
use reactive_values::{
    Reactive, Readable, WorkRequest, Worker, WorkerState, derived, set_time_limit_clock, worker_on,
};

use crate::view_tree::{at, frame_at, never_kept, sized, state, stopped_clock};

thread_local! {
    static SENT: RefCell<Option<WorkRequest<u32, u32>>> = const { RefCell::new(None) };
    static STAMPED: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

#[derive(Clone, Copy, Debug)]
struct Values {
    asked: Reactive<u32>,
    answered: Worker<u32>,
}

#[derive(Debug)]
struct Model {
    asked: u32,
}

fn make_values(model: &Model) -> Values {
    let asked = Reactive::new("asked", model.asked);
    Values {
        asked,
        answered: worker_on(
            "answered",
            move || asked.get(),
            |request| SENT.with_borrow_mut(|sent| *sent = Some(request)),
        ),
    }
}

fn stamp_values(model: &Model, values: &Values) {
    values.asked.set(model.asked);
    let state = values.answered.with(|state| format!("{state:?}"));
    STAMPED.with_borrow_mut(|stamped| stamped.push(state));
}

fn root(_: &Values) -> View<&'static str> {
    column(()).named("root")
}

const fn draw_nothing(_: &WorkerState<u32>, _: &DrawContext, _: &mut DisplayList) {}

fn root_drawn_from_the_answer(values: &Values) -> View<&'static str> {
    let answered = values.answered;
    let shown = derived("answer shown", move || answered.get());
    column(())
        .named("root")
        .style(sized(10.0, 10.0))
        .draw_from(shown, draw_nothing)
}

fn apply(model: Model, action: &'static str) -> Model {
    if action == "answer" {
        let sent = SENT
            .with_borrow_mut(Option::take)
            .expect("the worker value sent its request");
        sent.answer(9);
    }
    model
}

fn answer_on_a_wake(_: &Model, event: &HostEvent) -> Option<&'static str> {
    (event.kind == HostEventKind::WindowFocus(true)).then_some("answer")
}

const fn no_other_events(_: &Model, _: &HostEvent) -> Option<&'static str> {
    None
}

#[test]
fn a_worker_value_answered_from_another_thread_wakes_the_app_through_the_hosts_wake() {
    set_time_limit_clock(stopped_clock);
    let mut app = crate::support::kit_app_offered_its_thread_s_working_time(KitParts {
        model: Model { asked: 3 },
        make_values,
        stamp_values,
        root,
        apply,
        other_events: no_other_events,
        keeps_last_frame: never_kept,
    });
    let woken = Arc::new(AtomicBool::new(false));
    let woken_by_host = Arc::clone(&woken);
    app.wake_from_threads_with(ThreadWaker::new(move || {
        woken_by_host.store(true, Ordering::SeqCst);
    }));
    app.handle_event(at(
        0,
        HostEventKind::Started(state(Size::new(300.0, 200.0), 1.0)),
    ));
    app.draw_frame(frame_at(0));
    let sent = SENT
        .with_borrow_mut(Option::take)
        .expect("the worker value sent its request");

    std::thread::spawn(move || sent.answer(9))
        .join()
        .expect("the answering thread ends");

    assert!(woken.load(Ordering::SeqCst));
}

#[test]
fn a_worker_value_answered_by_an_action_is_stamped_answered_after_the_same_event() {
    set_time_limit_clock(stopped_clock);
    let mut app = crate::support::kit_app_offered_its_thread_s_working_time(KitParts {
        model: Model { asked: 3 },
        make_values,
        stamp_values,
        root,
        apply,
        other_events: answer_on_a_wake,
        keeps_last_frame: never_kept,
    });
    app.handle_event(at(
        0,
        HostEventKind::Started(state(Size::new(300.0, 200.0), 1.0)),
    ));
    app.draw_frame(frame_at(0));
    STAMPED.with_borrow_mut(Vec::clear);

    app.handle_event(at(10, HostEventKind::WindowFocus(true)));

    assert_eq!(
        STAMPED.with_borrow(Clone::clone),
        ["Pending(None)", "Ready(9)"]
    );
}

#[test]
fn an_answer_a_view_reads_taken_in_on_the_thread_s_wake_asks_for_a_frame() {
    set_time_limit_clock(stopped_clock);
    let mut app = crate::support::kit_app_offered_its_thread_s_working_time(KitParts {
        model: Model { asked: 3 },
        make_values,
        stamp_values,
        root: root_drawn_from_the_answer,
        apply,
        other_events: no_other_events,
        keeps_last_frame: never_kept,
    });
    app.handle_event(at(
        0,
        HostEventKind::Started(state(Size::new(300.0, 200.0), 1.0)),
    ));
    app.draw_frame(frame_at(0));
    app.drain_requests(&mut Vec::new());
    let sent = SENT
        .with_borrow_mut(Option::take)
        .expect("the worker value sent its request");
    std::thread::spawn(move || sent.answer(9))
        .join()
        .expect("the answering thread ends");

    app.handle_event(at(10, HostEventKind::WokenByThread));
    let mut requests = Vec::new();
    app.drain_requests(&mut requests);

    assert_eq!(requests, vec![HostRequest::Frame]);
}
