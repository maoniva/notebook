use reactive_values::{Reactive, Readable, derived, scope};

use crate::panic_message;

#[test]
fn a_value_made_outside_a_set_up_names_the_value_and_the_line() {
    let message = panic_message(|| {
        let _ = Reactive::new("search text", String::new());
    });

    assert_eq!(
        message,
        "the value `search text` was made at crates/reactive-values/tests/set_up.rs:8 outside a set-up, such as in \
         an event handler or while a derived value runs"
    );
}

#[test]
fn a_value_made_while_a_derived_value_runs_inside_a_set_up_names_the_value_and_the_line() {
    let message = panic_message(|| {
        let (making, _owner) = scope("sidebar", || {
            derived("making", || Reactive::new("made late", 0_u32).get())
        });
        let _ = making.get();
    });

    assert_eq!(
        message,
        "the value `made late` was made at crates/reactive-values/tests/set_up.rs:22 outside a set-up, such as in \
         an event handler or while a derived value runs"
    );
}
