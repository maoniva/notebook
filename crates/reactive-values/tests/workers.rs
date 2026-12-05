use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{Mutex, mpsc};
use std::thread;
use std::time::Duration;

use reactive_values::{
    CheckSwitch, Reactive, Readable, WorkRequest, Worker, WorkerState, check_derived_values,
    derived, scope, set_check_switch, set_interface_thread_wake, take_in_answers, worker,
    worker_on,
};

type Requests = Rc<RefCell<Vec<WorkRequest<String, usize>>>>;

struct Search {
    query: Reactive<String>,
    letters: Worker<usize>,
    requests: Requests,
}

fn search_answered_by_hand() -> Search {
    let requests: Requests = Rc::default();
    let sent = Rc::clone(&requests);
    let query = Reactive::new("query", String::from("milk"));
    let letters = worker_on(
        "query letters",
        move || query.get(),
        move |request| sent.borrow_mut().push(request),
    );
    Search {
        query,
        letters,
        requests,
    }
}

fn answer_on_another_thread(request: WorkRequest<String, usize>) {
    thread::spawn(move || {
        let letters = request.inputs().len();
        request.answer(letters);
    })
    .join()
    .expect("the answering thread ends");
}

fn oldest_request(requests: &Requests) -> WorkRequest<String, usize> {
    requests.borrow_mut().remove(0)
}

#[test]
fn a_worker_value_is_pending_with_nothing_until_its_first_answer_and_then_ready() {
    let (search, _owner) = scope("search", search_answered_by_hand);

    assert_eq!(search.letters.get(), WorkerState::Pending(None));
    assert_eq!(search.requests.borrow().len(), 1);

    answer_on_another_thread(oldest_request(&search.requests));

    assert!(take_in_answers());
    assert_eq!(search.letters.get(), WorkerState::Ready(4));
}

#[test]
fn a_worker_value_is_pending_with_its_last_ready_value_while_new_work_runs() {
    let (search, _owner) = scope("search", search_answered_by_hand);
    let _ = search.letters.get();
    answer_on_another_thread(oldest_request(&search.requests));
    assert!(take_in_answers());

    search.query.set(String::from("bread and butter"));

    assert_eq!(search.letters.get(), WorkerState::Pending(Some(4)));
    answer_on_another_thread(oldest_request(&search.requests));
    assert!(take_in_answers());
    assert_eq!(search.letters.get(), WorkerState::Ready(16));
}

#[test]
fn an_answer_to_a_request_that_is_no_longer_the_latest_is_dropped() {
    let (search, _owner) = scope("search", search_answered_by_hand);
    let _ = search.letters.get();
    search.query.set(String::from("eggs and flour"));
    let _ = search.letters.get();
    let first = oldest_request(&search.requests);
    let latest = oldest_request(&search.requests);

    answer_on_another_thread(first);

    assert!(!take_in_answers());
    assert_eq!(search.letters.get(), WorkerState::Pending(None));
    answer_on_another_thread(latest);
    assert!(take_in_answers());
    assert_eq!(search.letters.get(), WorkerState::Ready(14));
}

#[test]
fn a_newer_request_sets_the_stop_flag_of_the_one_before() {
    let (search, _owner) = scope("search", search_answered_by_hand);
    let _ = search.letters.get();
    let first_stop = search.requests.borrow()[0].stop_flag().clone();
    assert!(!first_stop.stop_asked());

    search.query.set(String::from("tea"));
    let _ = search.letters.get();

    assert!(first_stop.stop_asked());
    assert!(!search.requests.borrow()[1].stop_flag().stop_asked());
}

#[test]
fn dropping_a_worker_value_s_scope_sets_its_stop_flag_and_drops_a_later_answer() {
    let (search, owner) = scope("search", search_answered_by_hand);
    let _ = search.letters.get();
    let request = oldest_request(&search.requests);
    let stop = request.stop_flag().clone();

    drop(owner);

    assert!(stop.stop_asked());
    answer_on_another_thread(request);
    assert!(!take_in_answers());
}

#[test]
fn a_worker_value_asks_again_only_when_its_inputs_change() {
    let requests: Requests = Rc::default();
    let sent = Rc::clone(&requests);
    let ((query, letters), _owner) = scope("search", || {
        let query = Reactive::new("query", String::from("milk"));
        let letters = worker_on(
            "query letters",
            move || query.get().trim().to_owned(),
            move |request| sent.borrow_mut().push(request),
        );
        (query, letters)
    });
    let _ = letters.get();

    query.set(String::from(" milk "));
    let _ = letters.get();

    assert_eq!(requests.borrow().len(), 1);
    query.set(String::from("oats"));
    let _ = letters.get();
    assert_eq!(requests.borrow().len(), 2);
}

#[test]
fn a_read_takes_in_no_answer_that_arrived_after_its_request_was_sent() {
    let (search, _owner) = scope("search", search_answered_by_hand);
    assert_eq!(search.letters.get(), WorkerState::Pending(None));

    answer_on_another_thread(oldest_request(&search.requests));

    assert_eq!(search.letters.get(), WorkerState::Pending(None));
    assert!(take_in_answers());
    assert_eq!(search.letters.get(), WorkerState::Ready(4));
}

#[test]
fn the_check_switch_finds_no_missed_read_when_an_answer_arrives_before_the_check() {
    set_check_switch(CheckSwitch::On);
    let ((search, shown), _owner) = scope("search", || {
        let search = search_answered_by_hand();
        let letters = search.letters;
        let shown = derived("letters shown", move || match letters.get() {
            WorkerState::Ready(count) => format!("{count} letters"),
            WorkerState::Pending(_) => String::from("counting"),
        });
        (search, shown)
    });
    assert_eq!(shown.get(), "counting");

    answer_on_another_thread(oldest_request(&search.requests));

    assert_eq!(
        check_derived_values().map_err(|missed| missed.to_string()),
        Ok(())
    );
    assert!(take_in_answers());
    assert_eq!(shown.get(), "4 letters");
}

#[test]
fn an_answer_already_there_when_the_work_starts_is_taken_in_by_the_same_read() {
    let ((query, letters), _owner) = scope("search", || {
        let query = Reactive::new("query", String::from("milk"));
        let letters = worker_on(
            "query letters",
            move || query.get(),
            answer_on_another_thread,
        );
        (query, letters)
    });

    assert_eq!(letters.get(), WorkerState::Ready(4));
    query.set(String::from("oats"));
    assert_eq!(letters.get(), WorkerState::Ready(4));
    query.set(String::from("rye"));
    assert_eq!(letters.get(), WorkerState::Ready(3));
}

#[test]
fn a_derived_value_that_reads_a_worker_value_runs_again_once_its_answer_is_taken_in() {
    let ((search, shown), _owner) = scope("search", || {
        let search = search_answered_by_hand();
        let letters = search.letters;
        let shown = derived("letters shown", move || match letters.get() {
            WorkerState::Ready(count) => format!("{count} letters"),
            WorkerState::Pending(_) => String::from("counting"),
        });
        (search, shown)
    });
    assert_eq!(shown.get(), "counting");

    answer_on_another_thread(oldest_request(&search.requests));
    assert!(take_in_answers());

    assert_eq!(shown.get(), "4 letters");
}

fn wake_by_message() -> mpsc::Receiver<()> {
    let (woken, wakes) = mpsc::channel();
    set_interface_thread_wake(move || {
        let _ = woken.send(());
    });
    wakes
}

const PATIENCE: Duration = Duration::from_secs(10);

type Gate = Mutex<mpsc::Receiver<()>>;

fn wait_at(gate: &Gate) {
    let _ = gate
        .lock()
        .expect("only the worker thread waits at the gate")
        .recv_timeout(PATIENCE);
}

#[test]
fn work_on_the_worker_thread_answers_and_wakes_the_interface_thread() {
    let wakes = wake_by_message();
    let (open, gate) = mpsc::channel();
    let gate: Gate = Mutex::new(gate);
    let ((_, letters), _owner) = scope("search", || {
        let query = Reactive::new("query", String::from("butter"));
        let letters = worker(
            "query letters",
            move || query.get(),
            move |query: &String, _stop| {
                wait_at(&gate);
                query.len()
            },
        );
        (query, letters)
    });

    assert_eq!(letters.get(), WorkerState::Pending(None));
    let _ = open.send(());
    wakes
        .recv_timeout(PATIENCE)
        .expect("the answer wakes the interface thread");

    assert!(take_in_answers());
    assert_eq!(letters.get(), WorkerState::Ready(6));
}

#[test]
fn a_wake_set_after_the_request_was_sent_is_the_one_the_answer_calls() {
    let (search, _owner) = scope("search", search_answered_by_hand);
    let _ = search.letters.get();

    let wakes = wake_by_message();
    answer_on_another_thread(oldest_request(&search.requests));

    wakes
        .recv_timeout(PATIENCE)
        .expect("the answer calls the wake set after its request");
}

#[test]
fn work_on_the_worker_thread_sees_its_stop_flag_once_a_newer_request_is_made() {
    let (started, starts) = mpsc::channel();
    let (stopped, stops) = mpsc::channel();
    let ((query, letters), _owner) = scope("search", || {
        let query = Reactive::new("query", String::from("slow"));
        let letters = worker(
            "query letters",
            move || query.get(),
            move |query: &String, stop| {
                if query == "slow" {
                    let _ = started.send(());
                    while !stop.stop_asked() {
                        thread::yield_now();
                    }
                    let _ = stopped.send(());
                }
                query.len()
            },
        );
        (query, letters)
    });
    let _ = letters.get();
    starts.recv_timeout(PATIENCE).expect("the slow work starts");

    query.set(String::from("quick"));
    let _ = letters.get();

    stops
        .recv_timeout(PATIENCE)
        .expect("the slow work sees its stop flag");
}

#[test]
fn a_request_no_longer_the_latest_before_its_work_starts_is_not_worked_on() {
    let wakes = wake_by_message();
    let (open, gate) = mpsc::channel();
    let gate: Gate = Mutex::new(gate);
    let (ran, worked_on) = mpsc::channel();
    let ((query, letters), _owner) = scope("search", || {
        let query = Reactive::new("query", String::from("first"));
        let letters = worker(
            "query letters",
            move || query.get(),
            move |query: &String, _stop| {
                let _ = ran.send(query.clone());
                if query == "first" {
                    wait_at(&gate);
                }
                query.len()
            },
        );
        (query, letters)
    });
    let _ = letters.get();
    assert_eq!(worked_on.recv_timeout(PATIENCE), Ok(String::from("first")));
    query.set(String::from("second"));
    let _ = letters.get();
    query.set(String::from("third"));
    let _ = letters.get();

    let _ = open.send(());
    wakes
        .recv_timeout(PATIENCE)
        .expect("the latest answer wakes the interface thread");

    assert_eq!(worked_on.try_iter().collect::<Vec<_>>(), ["third"]);
    assert!(take_in_answers());
    assert_eq!(letters.get(), WorkerState::Ready(5));
}

#[test]
fn work_that_panics_panics_on_the_interface_thread_naming_the_worker_value() {
    let wakes = wake_by_message();
    let ((), _owner) = scope("search", || {
        let query = Reactive::new("query", String::from("milk"));
        let letters = worker(
            "query letters",
            move || query.get(),
            |query: &String, _stop| -> usize { panic!("no letters in {query}") },
        );
        let _ = letters.get();
    });
    wakes
        .recv_timeout(PATIENCE)
        .expect("the panic wakes the interface thread");

    let message = crate::panic_message(|| {
        let _ = take_in_answers();
    });

    assert_eq!(
        message,
        "the work of the worker value `query letters` panicked: no letters in milk"
    );
}
