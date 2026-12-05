use reactive_values::{Reactive, Readable, derived, live_values, scope};

use crate::panic_message;

#[test]
fn after_a_dead_read_inside_a_derived_value_is_caught_writes_and_set_ups_work_again() {
    let ((count, row_owner, shown), _list_owner) = scope("note list", || {
        let count = Reactive::new("count", 1_u32);
        let (title, row_owner) = scope("note list row 1", || {
            Reactive::new("row data", String::from("Plans"))
        });
        let shown = derived("shown title", move || title.get());
        (count, row_owner, shown)
    });
    assert_eq!(shown.get(), "Plans");
    drop(row_owner);
    let _ = panic_message(|| {
        let _ = shown.get();
    });

    count.set(2);
    let (again, _again_owner) = scope("again", || Reactive::new("again", 3_u32));

    assert_eq!(count.get(), 2);
    assert_eq!(again.get(), 3);
}

#[test]
fn after_a_panic_inside_a_set_up_is_caught_values_go_to_the_scope_current_then() {
    let ((), outer_owner) = scope("outer", || {
        let _ = panic_message(|| {
            let _ = scope("inner", || panic!("a set-up failed"));
        });
        let _ = Reactive::new("made after", 1_u32);
    });
    assert_eq!(live_values(), 1);

    drop(outer_owner);

    assert_eq!(live_values(), 0);
    assert_eq!(
        panic_message(|| {
            let _ = Reactive::new("outside", 0_u32);
        }),
        "the value `outside` was made at crates/reactive-values/tests/unwinding.rs:43 outside a set-up, such as in an \
         event handler or while a derived value runs"
    );
}
