use std::any::Any;
use std::cell::{Cell, RefCell};
use std::marker::PhantomData;
use std::panic::Location;
use std::rc::{Rc, Weak};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;

use crate::arena::{self, ArenaValue, DROPPED, ValueId};
use crate::gathered_reads::{GatheredReads, LastGathering};
use crate::graph::{
    self, Sources, next_stamp, record_read, run_again_for_check, run_outside_derived_values,
    run_recording,
};
use crate::reactive::ValueData;
use crate::read::Readable;

/// What a worker value holds: the answer to its latest request, or, while that work runs, the last answer it took in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WorkerState<T> {
    /// The answer to the latest request.
    Ready(T),
    /// The latest request is not answered yet; the last ready value, if there was one.
    Pending(Option<T>),
}

/// A flag the work can check to stop early: it is set once a newer request is made or the worker value is dropped.
#[derive(Clone, Debug, Default)]
pub struct StopFlag(Arc<AtomicBool>);

impl StopFlag {
    /// Whether the work's answer is no longer wanted.
    #[must_use]
    pub fn stop_asked(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }

    fn ask_to_stop(&self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

type Wake = Arc<dyn Fn() + Send + Sync>;
type WakeSlot = Arc<Mutex<Option<Wake>>>;

thread_local! {
    static WAKE: WakeSlot = Arc::default();
}

/// Sets what brings this thread round when work answers a worker value made on it, for answers to requests sent
/// before as well as after. The kit gives the host's wake.
pub fn set_interface_thread_wake(wake: impl Fn() + Send + Sync + 'static) {
    WAKE.with(|slot| *lock_wake_slot(slot) = Some(Arc::new(wake)));
}

fn lock_wake_slot(slot: &WakeSlot) -> std::sync::MutexGuard<'_, Option<Wake>> {
    slot.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

enum Answer<T> {
    Ready(T),
    WorkPanicked(String),
}

struct NumberedAnswer<T> {
    number: u64,
    answer: Answer<T>,
}

/// A worker value's request for work, sent to the thread that does it. It answers from there through
/// [`WorkRequest::answer`].
pub struct WorkRequest<I, T> {
    inputs: I,
    number: u64,
    stop_flag: StopFlag,
    answers: Sender<NumberedAnswer<T>>,
    wake: WakeSlot,
}

impl<I: std::fmt::Debug, T> std::fmt::Debug for WorkRequest<I, T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WorkRequest")
            .field("inputs", &self.inputs)
            .field("number", &self.number)
            .finish_non_exhaustive()
    }
}

impl<I, T> WorkRequest<I, T> {
    /// What the work is asked to work on.
    #[must_use]
    pub const fn inputs(&self) -> &I {
        &self.inputs
    }

    /// The flag set once this request is no longer the latest.
    #[must_use]
    pub const fn stop_flag(&self) -> &StopFlag {
        &self.stop_flag
    }

    /// Gives the answer to the interface thread and wakes it. An answer to a request that is no longer the latest, or
    /// to a worker value that was dropped, is dropped, with no wake.
    pub fn answer(self, answer: T) {
        if !self.stop_flag.stop_asked() {
            self.send(Answer::Ready(answer));
        }
    }

    fn send(self, answer: Answer<T>) {
        let numbered = NumberedAnswer {
            number: self.number,
            answer,
        };
        if self.answers.send(numbered).is_ok() {
            let wake = lock_wake_slot(&self.wake).clone();
            if let Some(wake) = wake {
                wake();
            }
        }
    }
}

trait AskForWork<T> {
    fn work_out_inputs_and_keep_if_changed(&self, name: &'static str) -> (bool, Sources);
    fn send_request(&self, number: u64, stop_flag: StopFlag, answers: Sender<NumberedAnswer<T>>);
    fn inputs_differ_when_worked_out_again(&self, name: &'static str) -> bool;
}

struct InputsAndSender<I, T> {
    inputs: Box<dyn Fn() -> I>,
    send_request: Box<dyn Fn(WorkRequest<I, T>)>,
    requested: RefCell<Option<I>>,
}

impl<I: Clone + PartialEq, T> AskForWork<T> for InputsAndSender<I, T> {
    fn work_out_inputs_and_keep_if_changed(&self, name: &'static str) -> (bool, Sources) {
        let (inputs, sources) = run_recording(name, &self.inputs);
        let mut requested = self.requested.borrow_mut();
        let changed = requested.as_ref() != Some(&inputs);
        if changed {
            *requested = Some(inputs);
        }
        (changed, sources)
    }

    fn send_request(&self, number: u64, stop_flag: StopFlag, answers: Sender<NumberedAnswer<T>>) {
        let inputs = self
            .requested
            .borrow()
            .clone()
            .expect("a request is sent after its inputs were worked out");
        (self.send_request)(WorkRequest {
            inputs,
            number,
            stop_flag,
            answers,
            wake: WAKE.with(Arc::clone),
        });
    }

    fn inputs_differ_when_worked_out_again(&self, name: &'static str) -> bool {
        let (again, _sources) = run_again_for_check(name, &self.inputs);
        self.requested.borrow().as_ref() != Some(&again)
    }
}

struct WorkerNode<T> {
    name: &'static str,
    asking: Box<dyn AskForWork<T>>,
    sources: RefCell<Sources>,
    up_to_date_at: Cell<u64>,
    latest_number: Cell<u64>,
    latest_stop_flag: RefCell<StopFlag>,
    answers: Receiver<NumberedAnswer<T>>,
    answer_sender: Sender<NumberedAnswer<T>>,
    state: RefCell<WorkerState<T>>,
    changed_at: Cell<u64>,
    dropped: Cell<bool>,
    last_gathering: LastGathering,
}

impl<T: PartialEq + 'static> WorkerNode<T> {
    fn bring_up_to_date(&self) -> u64 {
        let up_to_date_at = self.up_to_date_at.get();
        if up_to_date_at != graph::revision() {
            if up_to_date_at == 0 || self.sources.borrow().changed_since(up_to_date_at) {
                let (changed, sources) = self.asking.work_out_inputs_and_keep_if_changed(self.name);
                *self.sources.borrow_mut() = sources;
                if changed {
                    self.request();
                    self.take_in_waiting_answers();
                }
            }
            self.up_to_date_at.set(graph::revision());
        }
        self.changed_at.get()
    }

    fn request(&self) {
        let number = self.latest_number.get() + 1;
        self.latest_number.set(number);
        let stop_flag = StopFlag::default();
        self.latest_stop_flag
            .replace(stop_flag.clone())
            .ask_to_stop();
        self.mark_pending();
        let answers = self.answer_sender.clone();
        run_outside_derived_values(|| self.asking.send_request(number, stop_flag, answers));
    }

    fn mark_pending(&self) {
        let mut state = self.held_state();
        *state = match std::mem::replace(&mut *state, WorkerState::Pending(None)) {
            WorkerState::Ready(last) => {
                self.changed_at.set(next_stamp());
                WorkerState::Pending(Some(last))
            }
            pending @ WorkerState::Pending(_) => pending,
        };
    }

    fn take_in_waiting_answers(&self) -> bool {
        let mut taken_in = false;
        while let Ok(NumberedAnswer { number, answer }) = self.answers.try_recv() {
            match answer {
                Answer::WorkPanicked(message) => panic!(
                    "the work of the worker value `{}` panicked: {message}",
                    self.name
                ),
                Answer::Ready(answer) if number == self.latest_number.get() => {
                    taken_in |= self.write_state(WorkerState::Ready(answer));
                }
                Answer::Ready(_) => {}
            }
        }
        taken_in
    }

    fn held_state(&self) -> std::cell::RefMut<'_, WorkerState<T>> {
        let Ok(held) = self.state.try_borrow_mut() else {
            panic!(
                "the worker value `{}` took in new work or an answer while it was being read",
                self.name
            );
        };
        held
    }

    fn write_state(&self, state: WorkerState<T>) -> bool {
        let mut held = self.held_state();
        if *held == state {
            return false;
        }
        *held = state;
        self.changed_at.set(next_stamp());
        true
    }
}

trait TakesInAnswers {
    fn take_in_answers(&self) -> bool;
}

impl<T: PartialEq + 'static> TakesInAnswers for WorkerNode<T> {
    fn take_in_answers(&self) -> bool {
        !self.dropped.get() && self.take_in_waiting_answers()
    }
}

thread_local! {
    static LIVE_WORKERS: RefCell<Vec<Weak<dyn TakesInAnswers>>> = const { RefCell::new(Vec::new()) };
}

impl<T: PartialEq + 'static> ArenaValue for WorkerNode<T> {
    fn changed_at(&self) -> u64 {
        if self.dropped.get() {
            DROPPED
        } else {
            self.bring_up_to_date()
        }
    }

    fn differs_when_worked_out_again(&self) -> Option<&'static str> {
        if self.dropped.get() || self.up_to_date_at.get() != graph::revision() {
            return None;
        }
        self.asking
            .inputs_differ_when_worked_out_again(self.name)
            .then_some(self.name)
    }

    fn gather_written_reads(self: Rc<Self>, gathered: &mut GatheredReads) {
        if self.last_gathering.mark_reached_by(gathered) {
            gathered.push(self);
        }
    }

    fn mark_dropped(&self) {
        self.dropped.set(true);
        self.latest_stop_flag.borrow().ask_to_stop();
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Takes in every answer that reached this thread's worker values, as the kit does before a frame.
///
/// The kit calls it when the wake brings the thread round. A read takes in an answer only right after it sent a
/// request, so a frame sees one state of each worker value. Returns whether any worker value took in an answer.
///
/// # Panics
///
/// When the work of any request of a worker value panicked, the latest or not, naming the worker value and the work's
/// message.
#[must_use]
pub fn take_in_answers() -> bool {
    let workers = LIVE_WORKERS.with_borrow_mut(|workers| {
        workers.retain(|worker| worker.strong_count() > 0);
        workers.clone()
    });
    workers
        .iter()
        .filter_map(Weak::upgrade)
        .fold(false, |taken_in, worker| {
            worker.take_in_answers() | taken_in
        })
}

/// A handle to a worker value: worked out off the interface thread, ready or pending with its last value.
///
/// A read of a worker value inside [`Readable::with`]'s function of the same worker value, after a write to its
/// inputs, panics naming it, as it would have to send a request while its state is being read.
pub struct Worker<T> {
    id: ValueId,
    value_type: PhantomData<*const T>,
}

impl<T> Clone for Worker<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for Worker<T> {}

impl<T> PartialEq for Worker<T> {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

impl<T> std::fmt::Debug for Worker<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Worker(made at {})", self.id.made_at())
    }
}

type WorkerJob = Box<dyn FnOnce() + Send>;

thread_local! {
    static WAITING_JOBS: RefCell<Vec<WorkerJob>> = const { RefCell::new(Vec::new()) };
}

/// PROTOTYPE: runs the worker values' waiting work on the calling thread, where a platform has no threads.
pub fn run_waiting_jobs() {
    for job in WAITING_JOBS.take() {
        job();
    }
}

fn worker_thread() -> &'static Sender<WorkerJob> {
    static WORKER_THREAD: OnceLock<Sender<WorkerJob>> = OnceLock::new();
    WORKER_THREAD.get_or_init(|| {
        let (jobs, waiting_jobs) = mpsc::channel::<WorkerJob>();
        thread::Builder::new()
            .name(String::from("reactive-values worker"))
            .spawn(move || {
                for job in waiting_jobs {
                    let _caught_outside_the_work =
                        std::panic::catch_unwind(std::panic::AssertUnwindSafe(job));
                }
            })
            .expect("the worker thread starts");
        jobs
    })
}

fn panic_message(payload: &(dyn Any + Send)) -> String {
    payload
        .downcast_ref::<String>()
        .cloned()
        .or_else(|| {
            payload
                .downcast_ref::<&str>()
                .map(|message| (*message).to_owned())
        })
        .unwrap_or_else(|| String::from("a panic that carries no text"))
}

fn work_on<I, T>(request: WorkRequest<I, T>, work: &(impl Fn(&I, &StopFlag) -> T + ?Sized)) {
    if request.stop_flag().stop_asked() {
        return;
    }
    let worked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        work(request.inputs(), request.stop_flag())
    }));
    match worked {
        Ok(answer) => request.answer(answer),
        Err(payload) => request.send(Answer::WorkPanicked(panic_message(&*payload))),
    }
}

/// Makes a worker value named `name` in the current scope, whose `work` runs on the kit's one worker thread.
///
/// The first such worker value starts the thread. `inputs` is tracked as a derived value's function is; each time its
/// result changes, a new request goes to `work`, which can check the stop flag to give up early. A request no longer
/// the latest when the thread comes to it is not worked on. A panic in `work`, for any request, panics on the
/// interface thread at the next take-in of answers, by [`take_in_answers`] or a read right after a request, naming
/// the worker value.
///
/// # Panics
///
/// Outside a set-up, naming the value and the line; and when a request is sent if the worker thread could not be
/// started or has ended, which it does not, as it catches every panic.
#[track_caller]
#[must_use]
pub fn worker<I, T>(
    name: &'static str,
    inputs: impl Fn() -> I + 'static,
    work: impl Fn(&I, &StopFlag) -> T + Send + Sync + 'static,
) -> Worker<T>
where
    I: Clone + PartialEq + ValueData + 'static,
    T: PartialEq + ValueData + 'static,
{
    #[cfg(not(target_os = "emscripten"))]
    let jobs = worker_thread();
    let work = Arc::new(work);
    worker_on(name, inputs, move |request: WorkRequest<I, T>| {
        let work = Arc::clone(&work);
        #[cfg(target_os = "emscripten")]
        WAITING_JOBS.with_borrow_mut(|waiting| waiting.push(Box::new(move || work_on(request, &*work))));
        #[cfg(not(target_os = "emscripten"))]
        jobs.send(Box::new(move || work_on(request, &*work)))
            .expect("the worker thread runs as long as the program, catching every panic");
    })
}

/// Makes a worker value named `name` in the current scope, whose requests `send_request` sends where the work runs.
///
/// That may be the app's storage thread, for work that reads the library. The thread answers through
/// [`WorkRequest::answer`].
#[track_caller]
#[must_use]
pub fn worker_on<I, T>(
    name: &'static str,
    inputs: impl Fn() -> I + 'static,
    send_request: impl Fn(WorkRequest<I, T>) + 'static,
) -> Worker<T>
where
    I: Clone + PartialEq + ValueData + 'static,
    T: PartialEq + ValueData + 'static,
{
    let (answer_sender, answers) = mpsc::channel();
    let node = Rc::new(WorkerNode {
        name,
        asking: Box::new(InputsAndSender {
            inputs: Box::new(inputs),
            send_request: Box::new(send_request),
            requested: RefCell::new(None),
        }),
        sources: RefCell::new(Sources::default()),
        up_to_date_at: Cell::new(0),
        latest_number: Cell::new(0),
        latest_stop_flag: RefCell::new(StopFlag::default()),
        answers,
        answer_sender,
        state: RefCell::new(WorkerState::Pending(None)),
        changed_at: Cell::new(graph::revision()),
        dropped: Cell::new(false),
        last_gathering: LastGathering::default(),
    });
    let taking_in: Weak<dyn TakesInAnswers> = Rc::downgrade(&node) as Weak<WorkerNode<T>>;
    LIVE_WORKERS.with_borrow_mut(|workers| workers.push(taking_in));
    let node: Rc<dyn ArenaValue> = node;
    Worker {
        id: arena::insert(name, Location::caller(), node),
        value_type: PhantomData,
    }
}

impl<T: PartialEq + 'static> Readable<WorkerState<T>> for Worker<T> {
    #[track_caller]
    fn with<R>(&self, read: impl FnOnce(&WorkerState<T>) -> R) -> R {
        let node = arena::arena_value(self.id, Location::caller());
        let worker = arena::arena_value_as::<WorkerNode<T>>(&*node);
        worker.bring_up_to_date();
        record_read(&node);
        read(&worker.state.borrow())
    }
}
