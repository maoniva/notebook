use reactive_values::{
    CheckSwitch, Reactive, Readable, check_derived_values, derived, scope, set_check_switch,
};

use crate::panic_message;

#[test]
fn the_check_switch_fails_on_a_derived_value_that_missed_a_read() {
    set_check_switch(CheckSwitch::On);
    let ((count, doubled), _owner) = scope("counter", || {
        let count = Reactive::new("count", 1_u32);
        let doubled = derived("doubled without tracking", move || {
            count.get_untracked_for_kit() * 2
        });
        (count, doubled)
    });
    assert_eq!(doubled.get(), 2);
    assert_eq!(
        check_derived_values().map_err(|missed| missed.to_string()),
        Ok(())
    );

    count.set(4);
    assert_eq!(doubled.get(), 2);

    assert_eq!(
        check_derived_values().map_err(|missed| missed.to_string()),
        Err(String::from(
            "the derived value `doubled without tracking` kept a result that differs from working it out again: a read \
             went untracked"
        ))
    );
}

#[test]
fn the_check_switch_passes_derived_values_that_track_their_reads() {
    set_check_switch(CheckSwitch::On);
    let ((count, doubled), _owner) = scope("counter", || {
        let count = Reactive::new("count", 1_u32);
        let doubled = derived("doubled", move || count.get() * 2);
        (count, doubled)
    });
    assert_eq!(doubled.get(), 2);

    count.set(4);
    assert_eq!(doubled.get(), 8);

    assert_eq!(
        check_derived_values().map_err(|missed| missed.to_string()),
        Ok(())
    );
}

#[test]
fn with_the_check_switch_off_nothing_is_worked_out_again() {
    let ((count, doubled), _owner) = scope("counter", || {
        let count = Reactive::new("count", 1_u32);
        let doubled = derived("doubled without tracking", move || {
            count.get_untracked_for_kit() * 2
        });
        (count, doubled)
    });
    assert_eq!(doubled.get(), 2);
    count.set(4);

    assert_eq!(
        check_derived_values().map_err(|missed| missed.to_string()),
        Ok(())
    );
    assert_eq!(doubled.runs(), 1);
}

#[cfg(debug_assertions)]
#[test]
fn a_write_made_while_a_derived_value_runs_panics_in_a_debug_build() {
    let ((count, writing), _owner) = scope("counter", || {
        let count = Reactive::new("count", 1_u32);
        let writing = derived("writing", move || count.set(2));
        (count, writing)
    });

    let message = panic_message(|| writing.get());

    assert_eq!(
        message,
        "the value `count` was written at crates/reactive-values/tests/checks.rs:78 while the derived value `writing` \
         ran: a derived value has no effects"
    );
    assert_eq!(count.get_untracked_for_kit(), 1);
}

#[test]
fn the_check_switch_skips_a_derived_value_not_read_since_the_last_write() {
    set_check_switch(CheckSwitch::On);
    let ((count, doubled), _owner) = scope("counter", || {
        let count = Reactive::new("count", 1_u32);
        let doubled = derived("doubled without tracking", move || {
            count.get_untracked_for_kit() * 2
        });
        (count, doubled)
    });
    assert_eq!(doubled.get(), 2);

    count.set(4);

    assert_eq!(
        check_derived_values().map_err(|missed| missed.to_string()),
        Ok(())
    );
    assert_eq!(doubled.runs(), 1);
}

#[test]
fn the_check_switch_says_whether_it_is_on() {
    let before = reactive_values::check_switch();
    set_check_switch(CheckSwitch::On);

    assert_eq!(before, CheckSwitch::Off);
    assert_eq!(reactive_values::check_switch(), CheckSwitch::On);
}
