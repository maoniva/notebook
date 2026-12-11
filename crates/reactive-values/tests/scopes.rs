use std::cell::Cell;

use reactive_values::{Derived, Reactive, Readable, derived, derived_for_kit, live_values, scope};

#[test]
fn dropping_a_scope_drops_its_values_and_those_of_every_scope_inside_it() {
    let (inner_owners, sidebar_owner) = scope("sidebar", || {
        let _search = Reactive::new("search text", String::new());
        let (row_owner, list_owner) = scope("note list", || {
            let _rows = Reactive::new("rows", 2_u32);
            let ((), row_owner) = scope("note list row 1", || {
                let _data = Reactive::new("row data", String::from("Groceries"));
                let _marked = Reactive::new("row marked", false);
            });
            row_owner
        });
        (row_owner, list_owner)
    });
    let ((), other_owner) = scope("toolbar", || {
        let _shown = Reactive::new("toolbar shown", true);
    });
    assert_eq!(live_values(), 5);

    drop(sidebar_owner);

    assert_eq!(live_values(), 1);
    drop(inner_owners);
    assert_eq!(live_values(), 1);
    drop(other_owner);
    assert_eq!(live_values(), 0);
}

#[test]
fn dropping_an_inner_scope_leaves_the_outer_scope_s_values() {
    let ((count, row_owner), _list_owner) = scope("note list", || {
        let count = Reactive::new("rows", 3_u32);
        let ((), row_owner) = scope("note list row 1", || {
            let _data = Reactive::new("row data", String::new());
        });
        (count, row_owner)
    });

    drop(row_owner);

    assert_eq!(live_values(), 1);
    assert_eq!(count.get(), 3);
}

thread_local! {
    static FREED_MARKS: Cell<u32> = const { Cell::new(0) };
}

#[derive(PartialEq)]
struct CountedMark;

impl Drop for CountedMark {
    fn drop(&mut self) {
        FREED_MARKS.set(FREED_MARKS.get() + 1);
    }
}

#[test]
fn a_cycle_of_values_read_before_its_scope_is_dropped_leaves_no_live_value_and_frees_its_data() {
    let (reads_the_cycle, owner) = scope("cycle", || {
        let holder = Reactive::new_for_kit("holder", (CountedMark, None::<Derived<u64>>));
        let reader = derived_for_kit("reader", move || {
            holder.with(|(_, reader)| reader.map_or(0, |reader| reader.runs()))
        });
        holder.set((CountedMark, Some(reader)));
        derived("reads the cycle", move || reader.get())
    });
    assert_eq!(reads_the_cycle.get(), 0);
    assert_eq!(live_values(), 3);
    assert_eq!(FREED_MARKS.get(), 1);

    drop(owner);

    assert_eq!(live_values(), 0);
    assert_eq!(FREED_MARKS.get(), 2);
}

#[test]
fn values_made_after_a_dropped_scope_take_its_places_and_still_read_their_own() {
    let (old, owner) = scope("old row", || Reactive::new("row data", 1_u32));
    drop(owner);

    let (new, _owner) = scope("new row", || Reactive::new("row data", 2_u32));

    assert_eq!(new.get(), 2);
    assert_eq!(
        crate::panic_message(|| {
            let _ = old.get();
        }),
        "a value made at crates/reactive-values/tests/scopes.rs:84 was read at crates/reactive-values/tests/scopes.rs:92 \
         after its scope was dropped, and its place in the arena was used again"
    );
}

#[test]
fn a_value_is_live_until_its_scope_is_dropped() {
    let (search, owner) = scope("sidebar", || Reactive::new("search text", String::new()));
    assert!(search.is_live());

    drop(owner);

    assert!(!search.is_live());
}
