use std::cell::RefCell;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use geometry::Size;
use host_contract::{App, HostEvent, HostEventKind, ThreadWaker};
use interface_kit::{KitApp, KitParts, View, column};
use reactive_values::{Reactive, Readable, WorkRequest, Worker, set_time_limit_clock, worker_on};

use crate::view_tree::{at, frame_at, never_kept, state, stopped_clock};

thread_local! {
    static SENT: RefCell<Option<WorkRequest<u32, u32>>> = const { RefCell::new(None) };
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
    values.answered.with(|_| ());
}

fn root(_: &Values) -> View<&'static str> {
    column(()).named("root")
}

const fn apply(model: Model, _: &'static str) -> Model {
    model
}

const fn no_other_events(_: &Model, _: &HostEvent) -> Option<&'static str> {
    None
}

#[test]
fn a_worker_value_answered_from_another_thread_wakes_the_app_through_the_hosts_wake() {
    set_time_limit_clock(stopped_clock);
    let mut app = KitApp::new(KitParts {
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
