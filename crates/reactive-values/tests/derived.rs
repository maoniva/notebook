use reactive_values::{Derived, Reactive, Readable, derived, derived_value_runs, revision, scope};

struct Counter {
    count: Reactive<u32>,
    doubled: Derived<u32>,
}

fn counter() -> Counter {
    let count = Reactive::new("count", 1_u32);
    let doubled = derived("doubled", move || count.get() * 2);
    Counter { count, doubled }
}

#[test]
fn a_derived_value_runs_when_first_read_and_not_before() {
    let (counter, _owner) = scope("counter", counter);
    assert_eq!(counter.doubled.runs(), 0);

    assert_eq!(counter.doubled.get(), 2);

    assert_eq!(counter.doubled.runs(), 1);
}

#[test]
fn a_derived_value_whose_sources_did_not_change_does_not_run() {
    let (counter, _owner) = scope("counter", counter);
    let (unrelated, _unrelated_owner) = scope("toolbar", || Reactive::new("toolbar shown", false));
    assert_eq!(counter.doubled.get(), 2);
    counter.count.set(1);
    unrelated.set(true);

    assert_eq!(revision(), 2);
    assert_eq!(counter.doubled.get(), 2);
    assert_eq!(counter.doubled.get(), 2);

    assert_eq!(counter.doubled.runs(), 1);
}

#[test]
fn a_derived_value_runs_again_when_read_after_a_source_changed() {
    let (counter, _owner) = scope("counter", counter);
    assert_eq!(counter.doubled.get(), 2);

    counter.count.set(5);

    assert_eq!(counter.doubled.runs(), 1);
    assert_eq!(counter.doubled.get(), 10);
    assert_eq!(counter.doubled.runs(), 2);
    assert_eq!(counter.doubled.changed_at(), 2);
}

#[test]
fn a_result_that_compares_equal_takes_no_new_stamp() {
    let ((count, is_even, shown), _owner) = scope("parity", || {
        let count = Reactive::new("count", 2_u32);
        let is_even = derived("is even", move || count.get() % 2 == 0);
        let shown = derived("shown", move || if is_even.get() { "even" } else { "odd" });
        (count, is_even, shown)
    });
    assert_eq!(shown.get(), "even");
    assert_eq!(is_even.changed_at(), 1);

    count.set(4);

    assert_eq!(revision(), 2);
    assert_eq!(shown.get(), "even");
    assert_eq!(is_even.runs(), 2);
    assert_eq!(is_even.changed_at(), 1);
    assert_eq!(shown.runs(), 1);
}

#[test]
fn a_source_read_only_in_a_branch_not_taken_runs_nothing_again() {
    let ((wanted, detail, line), _owner) = scope("row", || {
        let wanted = Reactive::new("detail wanted", false);
        let detail = Reactive::new("detail", String::from("first"));
        let line = derived("line", move || {
            if wanted.get() {
                detail.get()
            } else {
                String::from("none")
            }
        });
        (wanted, detail, line)
    });
    assert_eq!(line.get(), "none");

    detail.set(String::from("second"));

    assert_eq!(line.get(), "none");
    assert_eq!(line.runs(), 1);
    wanted.set(true);
    assert_eq!(line.get(), "second");
}

#[test]
fn a_mapped_handle_is_worked_out_again_at_each_read() {
    let ((title, letters), _owner) = scope("note row", || {
        let title = Reactive::new("title", String::from("Groceries"));
        let shown = title.map(String::len);
        let letters = derived("letters", move || shown.get());
        (title, letters)
    });
    assert_eq!(letters.get(), 9);

    title.set(String::from("Plans"));

    assert_eq!(letters.get(), 5);
}

#[test]
fn derived_values_that_read_each_other_panic_naming_the_one_read_while_it_ran() {
    let message = crate::panic_message(|| {
        let ((), _owner) = scope("cycle", || {
            let holder = Reactive::new_for_kit("holder", None::<Derived<u32>>);
            let first = reactive_values::derived_for_kit("first", move || {
                holder.get().map_or(0, |second| second.get())
            });
            let second = derived("second", move || first.get() + 1);
            holder.set(Some(second));
            let _ = first.get();
        });
    });

    assert_eq!(
        message,
        "the derived value `first` was read while it ran: derived values that read each other make a cycle"
    );
}

#[test]
fn a_derived_value_worked_out_again_inside_its_own_read_names_the_value_and_the_line() {
    let (counter, _owner) = scope("counter", counter);
    assert_eq!(counter.doubled.get(), 2);

    let message = crate::panic_message(|| {
        let _ = counter.doubled.with(|kept| {
            counter.count.set(*kept + 5);
            counter.doubled.get()
        });
    });

    assert_eq!(
        message,
        "the derived value `doubled` was worked out again at crates/reactive-values/tests/derived.rs:139 while it \
         was being read"
    );
}

#[test]
fn the_runs_of_a_derived_value_are_read_by_its_name_while_its_scope_lasts() {
    let (counter, owner) = scope("counter", counter);
    let before_it_is_read = derived_value_runs("doubled");
    let _ = counter.doubled.get();
    let once_read = derived_value_runs("doubled");
    let of_a_value_not_derived = derived_value_runs("count");
    drop(owner);

    assert_eq!(
        (
            before_it_is_read,
            once_read,
            of_a_value_not_derived,
            derived_value_runs("doubled")
        ),
        (Some(0), Some(1), None, None)
    );
}
