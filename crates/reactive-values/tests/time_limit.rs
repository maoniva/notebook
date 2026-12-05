use std::time::{Duration, Instant};

use reactive_values::{Readable, derived, scope};

fn run_for(duration: Duration) -> u32 {
    let started = Instant::now();
    let mut turns = 0_u32;
    while started.elapsed() < duration {
        turns = turns.wrapping_add(1);
    }
    turns
}

#[cfg(debug_assertions)]
#[test]
fn a_derived_value_that_runs_past_the_time_limit_panics_naming_it_in_a_debug_build() {
    let (slow, _owner) = scope("slow", || {
        derived("slow on purpose", || run_for(Duration::from_millis(20)) > 0)
    });

    let message = crate::panic_message(|| {
        let _ = slow.get();
    });

    assert_eq!(
        message,
        "the derived value `slow on purpose` ran longer than the time limit of 4 ms: move its work into a worker value"
    );
}

#[test]
fn a_derived_value_within_the_time_limit_runs_as_usual() {
    let (quick, _owner) = scope("quick", || derived("quick", || run_for(Duration::ZERO)));

    assert_eq!(quick.get(), 0);
}
