use std::time::Duration;

#[cfg(debug_assertions)]
use host_shared::offer_thread_working_time_to_time_limit;
use host_shared::thread_working_time;
#[cfg(debug_assertions)]
use reactive_values::{Readable, derived, scope, set_time_limit_clock};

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

#[cfg(debug_assertions)]
fn work_until_the_thread_has_worked_for_millis(millis: u64) -> bool {
    let started = thread_working_time();
    while thread_working_time().saturating_sub(started) < Duration::from_millis(millis) {
        std::hint::spin_loop();
    }
    true
}

#[cfg(debug_assertions)]
fn panic_message_on_a_thread_of_its_own(run: impl FnOnce() + Send + 'static) -> String {
    let payload = std::thread::spawn(run).join().expect_err("the run panics");
    payload
        .downcast_ref::<String>()
        .cloned()
        .or_else(|| {
            payload
                .downcast_ref::<&str>()
                .map(|message| (*message).to_owned())
        })
        .expect("a panic carries its message as text")
}

#[cfg(debug_assertions)]
#[test]
fn a_thread_offered_its_working_time_by_the_host_s_offer_is_held_to_the_time_limit() {
    let message = panic_message_on_a_thread_of_its_own(|| {
        offer_thread_working_time_to_time_limit();
        let (slow, _owner) = scope("slow", || {
            derived("slow on purpose", || {
                work_until_the_thread_has_worked_for_millis(20)
            })
        });
        let _ = slow.get();
    });

    assert_eq!(
        message,
        "the value `slow on purpose` was worked out for longer than the time limit of 4 ms: move the work into a \
         worker value"
    );
}

#[cfg(debug_assertions)]
const fn stopped_time_limit_clock() -> Duration {
    Duration::ZERO
}

#[cfg(debug_assertions)]
#[test]
fn a_stopped_clock_set_before_the_host_s_offer_stays_so_a_slow_value_does_not_panic() {
    let worked_out = std::thread::spawn(|| {
        set_time_limit_clock(stopped_time_limit_clock);
        offer_thread_working_time_to_time_limit();
        let (slow, _owner) = scope("slow", || {
            derived("slow on purpose", || {
                work_until_the_thread_has_worked_for_millis(20)
            })
        });
        slow.get()
    })
    .join();

    assert!(matches!(worked_out, Ok(true)));
}
