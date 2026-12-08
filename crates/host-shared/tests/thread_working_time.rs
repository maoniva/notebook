use std::time::Duration;

use host_shared::{offer_thread_working_time_to_time_limit, thread_working_time};
use reactive_values::{Derived, Readable, ScopeOwner, derived, scope, set_time_limit_clock};

fn work_a_fixed_amount() -> u64 {
    (0..20_000_000_u64).fold(0, |sum, step| std::hint::black_box(sum.wrapping_add(step)))
}

#[test]
fn the_thread_s_working_time_moves_while_it_works() {
    let started = thread_working_time();

    std::hint::black_box(work_a_fixed_amount());

    assert!(thread_working_time() > started);
}

#[test]
fn the_thread_s_working_time_leaves_out_a_wait() {
    let started = thread_working_time();

    std::thread::sleep(Duration::from_millis(8));

    assert!(thread_working_time().saturating_sub(started) < Duration::from_millis(8));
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
fn a_thread_offered_its_working_time_by_the_host_s_offer_is_held_to_the_time_limit() {
    let message = on_a_thread_of_its_own(|| {
        offer_thread_working_time_to_time_limit();
        let (slow, _owner) = slow_derived_value();
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| slow.get()))
            .expect_err("the slow value panics")
            .downcast_ref::<String>()
            .cloned()
    });

    assert_eq!(
        message.as_deref(),
        Some(
            "the value `slow on purpose` was worked out for longer than the time limit of 4 ms: move the work into a \
             worker value"
        )
    );
}

const fn read_zero() -> Duration {
    Duration::ZERO
}

#[test]
fn a_clock_set_before_the_host_s_offer_stays() {
    let read = on_a_thread_of_its_own(|| {
        set_time_limit_clock(read_zero);
        offer_thread_working_time_to_time_limit();
        let (slow, _owner) = slow_derived_value();
        slow.get()
    });

    assert!(read);
}
