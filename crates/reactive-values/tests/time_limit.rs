use std::cell::Cell;
use std::time::{Duration, Instant};

use reactive_values::{Readable, WorkerState, derived, scope, set_time_limit_clock, worker_on};

thread_local! {
    static FIXED_CLOCK: Cell<Duration> = const { Cell::new(Duration::ZERO) };
}

fn read_fixed_clock() -> Duration {
    FIXED_CLOCK.get()
}

fn take_millis(millis: u64) -> bool {
    FIXED_CLOCK.set(FIXED_CLOCK.get() + Duration::from_millis(millis));
    true
}

fn with_fixed_clock() {
    set_time_limit_clock(read_fixed_clock);
}

#[cfg(debug_assertions)]
#[test]
fn a_derived_value_made_slow_on_purpose_panics_naming_it_in_a_debug_build() {
    let (slow, _owner) = scope("slow", || {
        derived("slow on purpose", || {
            let started = Instant::now();
            while started.elapsed() < Duration::from_millis(20) {
                std::hint::spin_loop();
            }
            true
        })
    });

    let message = crate::panic_message(|| {
        let _ = slow.get();
    });

    assert_eq!(
        message,
        "the value `slow on purpose` was worked out for longer than the time limit of 4 ms: move the work into a \
         worker value"
    );
}

#[cfg(debug_assertions)]
#[test]
fn a_worker_value_s_inputs_that_run_past_the_time_limit_panic_naming_it_in_a_debug_build() {
    with_fixed_clock();
    let (slow, _owner) = scope("slow", || {
        worker_on("slow inputs", || take_millis(5), |_request| {})
    });

    let message = crate::panic_message(|| {
        let _: WorkerState<bool> = slow.get();
    });

    assert_eq!(
        message,
        "the value `slow inputs` was worked out for longer than the time limit of 4 ms: move the work into a worker \
         value"
    );
}

#[test]
fn the_time_limit_leaves_out_the_runs_of_the_values_a_derived_value_brings_up_to_date() {
    with_fixed_clock();
    let (all_ran, _owner) = scope("all ran", || {
        let parts = ["first", "second", "third"].map(|name| derived(name, || take_millis(3)));
        derived("all ran", move || {
            parts.iter().all(Readable::get) && take_millis(4)
        })
    });

    assert!(all_ran.get());
}

#[cfg(debug_assertions)]
#[test]
fn a_derived_value_whose_own_run_passes_the_limit_is_named_and_not_the_values_it_read() {
    with_fixed_clock();
    let (all_ran, _owner) = scope("all ran", || {
        let part = derived("part", || take_millis(3));
        derived("all ran", move || part.get() && take_millis(5))
    });

    let message = crate::panic_message(|| {
        let _ = all_ran.get();
    });

    assert_eq!(
        message,
        "the value `all ran` was worked out for longer than the time limit of 4 ms: move the work into a worker value"
    );
}
