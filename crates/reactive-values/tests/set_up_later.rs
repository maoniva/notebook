use reactive_values::{Reactive, current_scope_id, live_values, scope, set_up_in_scope_for_kit};

use crate::panic_message;

#[test]
fn a_set_up_run_later_in_a_scope_makes_its_values_and_scopes_there() {
    let (outer_scope, outer_owner) = scope("outer", current_scope_id);
    let (inner_owner, _other_owner) = scope("other", || {
        set_up_in_scope_for_kit(outer_scope, || {
            let _shown = Reactive::new("shown", true);
            let ((), inner_owner) = scope("inner", || {
                let _data = Reactive::new("inner data", 1_u32);
            });
            inner_owner
        })
    });
    assert_eq!(live_values(), 2);

    drop(outer_owner);

    assert_eq!(live_values(), 0);
    drop(inner_owner);
}

#[test]
fn a_set_up_run_in_a_dropped_scope_panics_naming_the_scope() {
    let (dropped_scope, owner) = scope("note list row 3", current_scope_id);
    drop(owner);

    let message = panic_message(|| set_up_in_scope_for_kit(dropped_scope, || ()));

    assert_eq!(
        message,
        "a set-up was run in the scope `note list row 3` after it was dropped"
    );
}
