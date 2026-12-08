use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use host_shared::thread_working_time;
use reactive_values::{
    CheckSwitch, Derived, Reactive, Readable, ScopeOwner, WorkerState, check_derived_values,
    derived, offer_time_limit_clock, scope, set_check_switch, set_time_limit_clock, worker_on,
};

thread_local! {
    static FIXED_CLOCK: Cell<Duration> = const { Cell::new(Duration::ZERO) };
}

fn read_fixed_clock() -> Duration {
    FIXED_CLOCK.get()
}

fn advance_fixed_clock_by_millis(millis: u64) -> bool {
    FIXED_CLOCK.set(FIXED_CLOCK.get() + Duration::from_millis(millis));
    true
}

fn time_limit_reads_a_fixed_clock_to_compare_literal_millis() {
    set_time_limit_clock(read_fixed_clock);
}

fn work_until_the_thread_has_worked_for_millis(millis: u64) -> bool {
    let started = thread_working_time();
    while thread_working_time().saturating_sub(started) < Duration::from_millis(millis) {
        std::hint::spin_loop();
    }
    true
}

fn slow_derived_value() -> (Derived<bool>, ScopeOwner) {
    scope("slow", || {
        derived("slow on purpose", || {
            work_until_the_thread_has_worked_for_millis(20)
        })
    })
}

fn on_a_thread_of_its_own<T: Send + 'static>(run: impl FnOnce() -> T + Send + 'static) -> T {
    std::thread::spawn(run)
        .join()
        .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
}

#[cfg(debug_assertions)]
#[test]
fn a_derived_value_that_works_past_the_limit_by_the_thread_s_working_time_panics_naming_it_in_a_debug_build()
 {
    set_time_limit_clock(thread_working_time);
    let (slow, _owner) = slow_derived_value();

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
fn a_derived_value_that_waits_past_the_limit_without_working_is_not_held_to_it() {
    set_time_limit_clock(thread_working_time);
    let (waits, _owner) = scope("waits", || {
        derived("waits on purpose", || {
            std::thread::sleep(Duration::from_millis(8));
            true
        })
    });

    assert!(waits.get());
}

#[cfg(debug_assertions)]
#[test]
fn a_thread_offered_its_working_time_is_held_to_the_limit_by_it() {
    let message = on_a_thread_of_its_own(|| {
        offer_time_limit_clock(thread_working_time);
        let (slow, _owner) = slow_derived_value();
        crate::panic_message(|| {
            let _ = slow.get();
        })
    });

    assert_eq!(
        message,
        "the value `slow on purpose` was worked out for longer than the time limit of 4 ms: move the work into a \
         worker value"
    );
}

#[test]
fn a_clock_set_before_the_offer_of_the_thread_s_working_time_stays() {
    time_limit_reads_a_fixed_clock_to_compare_literal_millis();
    offer_time_limit_clock(thread_working_time);
    let (slow, _owner) = slow_derived_value();

    assert!(slow.get());
}

#[cfg(debug_assertions)]
#[test]
fn a_thread_given_no_clock_times_nothing() {
    let read = on_a_thread_of_its_own(|| {
        let (slow, _owner) = slow_derived_value();
        slow.get()
    });

    assert!(read);
}

#[cfg(debug_assertions)]
#[test]
fn a_worker_value_s_inputs_that_run_past_the_time_limit_panic_naming_it_in_a_debug_build() {
    time_limit_reads_a_fixed_clock_to_compare_literal_millis();
    let (slow, _owner) = scope("slow", || {
        worker_on(
            "slow inputs",
            || advance_fixed_clock_by_millis(5),
            |_request| {},
        )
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
    time_limit_reads_a_fixed_clock_to_compare_literal_millis();
    let (all_ran, _owner) = scope("all ran", || {
        let parts = ["first", "second", "third"]
            .map(|name| derived(name, || advance_fixed_clock_by_millis(3)));
        derived("all ran", move || {
            parts.iter().all(Readable::get) && advance_fixed_clock_by_millis(4)
        })
    });

    assert!(all_ran.get());
}

#[cfg(debug_assertions)]
#[test]
fn a_derived_value_whose_own_run_passes_the_limit_is_named_and_not_the_values_it_read() {
    time_limit_reads_a_fixed_clock_to_compare_literal_millis();
    let (all_ran, _owner) = scope("all ran", || {
        let part = derived("part", || advance_fixed_clock_by_millis(3));
        derived("all ran", move || {
            part.get() && advance_fixed_clock_by_millis(5)
        })
    });

    let message = crate::panic_message(|| {
        let _ = all_ran.get();
    });

    assert_eq!(
        message,
        "the value `all ran` was worked out for longer than the time limit of 4 ms: move the work into a worker value"
    );
}

#[test]
fn the_check_switch_s_second_run_is_not_held_to_the_time_limit() {
    time_limit_reads_a_fixed_clock_to_compare_literal_millis();
    set_check_switch(CheckSwitch::On);
    let millis_per_run = Rc::new(Cell::new(3));
    let read_millis = Rc::clone(&millis_per_run);
    let (counted, _owner) = scope("counted", || {
        derived("counted", move || {
            advance_fixed_clock_by_millis(read_millis.get())
        })
    });
    assert!(counted.get());

    millis_per_run.set(5);

    assert_eq!(
        check_derived_values().map_err(|missed| missed.to_string()),
        Ok(())
    );
}

#[test]
fn sending_a_request_counts_toward_no_derived_value_s_own_time_and_its_reads_are_no_sources() {
    time_limit_reads_a_fixed_clock_to_compare_literal_millis();
    let ((destination, shown), _owner) = scope("search", || {
        let query = Reactive::new("query", String::from("milk"));
        let destination = Reactive::new("destination", String::from("worker"));
        let letters = worker_on(
            "query letters",
            move || query.get(),
            move |_request: reactive_values::WorkRequest<String, usize>| {
                let _ = destination.get();
                advance_fixed_clock_by_millis(5);
            },
        );
        let shown = derived("letters shown", move || {
            letters.get() == WorkerState::Pending(None)
        });
        (destination, shown)
    });
    assert!(shown.get());

    destination.set(String::from("storage"));

    assert!(shown.get());
    assert_eq!(shown.runs(), 1);
}
