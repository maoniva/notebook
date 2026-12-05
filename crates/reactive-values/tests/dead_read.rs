use reactive_values::{Reactive, Readable, derived, scope};

use crate::panic_message;

#[test]
fn reading_a_value_after_its_scope_was_dropped_names_the_value_both_places_and_the_scope() {
    let (title, owner) = scope("note list row 240", || {
        Reactive::new("row data", String::from("Groceries"))
    });
    drop(owner);

    let message = panic_message(|| {
        let _ = title.get();
    });

    assert_eq!(
        message,
        "the value `row data`, made at crates/reactive-values/tests/dead_read.rs:8, was read at \
         crates/reactive-values/tests/dead_read.rs:13 after its scope `note list row 240` was dropped"
    );
}

#[test]
fn a_derived_value_that_read_a_dropped_value_runs_again_and_names_the_read_inside_it() {
    let ((row_owner, shown), _list_owner) = scope("note list", || {
        let (title, row_owner) = scope("note list row 7", || {
            Reactive::new("row data", String::from("Plans"))
        });
        let shown = derived("shown title", move || title.get());
        (row_owner, shown)
    });
    assert_eq!(shown.get(), "Plans");
    drop(row_owner);

    let message = panic_message(|| {
        let _ = shown.get();
    });

    assert_eq!(
        message,
        "the value `row data`, made at crates/reactive-values/tests/dead_read.rs:27, was read at \
         crates/reactive-values/tests/dead_read.rs:29 after its scope `note list row 7` was dropped"
    );
}
