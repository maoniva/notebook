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
        let ((), _owner) = scope("sidebar", || {
            let making = derived("making", || Reactive::new("made late", 0_u32).get());
            let _ = making.get();
        });
    });

    assert_eq!(
        message,
        "the value `made late` was made at crates/reactive-values/tests/set_up.rs:22 outside a set-up, such as in \
         an event handler or while a derived value runs"
    );
}

#[test]
fn a_scope_made_while_a_derived_value_runs_names_the_scope_the_line_and_the_derived_value() {
    let message = panic_message(|| {
        let ((), _owner) = scope("sidebar", || {
            let making = derived("making", || {
                scope("made late", || Reactive::new("late", 0_u32)).0.get()
            });
            let _ = making.get();
        });
    });

    assert_eq!(
        message,
        "the scope `made late` was made at crates/reactive-values/tests/set_up.rs:39 while the derived value `making` \
         ran: values are made only during a set-up"
    );
}
