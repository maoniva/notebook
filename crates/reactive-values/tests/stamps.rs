use reactive_values::{Reactive, Readable, revision, scope};

#[test]
fn a_write_stamps_the_value_with_a_new_revision() {
    let (count, _owner) = scope("counter", || Reactive::new("count", 1_u32));
    assert_eq!(revision(), 1);
    assert_eq!(count.changed_at(), 1);

    count.set(2);

    assert_eq!(revision(), 2);
    assert_eq!(count.changed_at(), 2);
    assert_eq!(count.get_untracked_for_kit(), 2);
}

#[test]
fn a_write_of_an_equal_value_takes_no_stamp() {
    let (count, _owner) = scope("counter", || Reactive::new("count", 1_u32));

    count.set(1);

    assert_eq!(revision(), 1);
    assert_eq!(count.changed_at(), 1);
}

#[test]
fn a_write_to_a_value_while_it_is_being_read_names_the_value_and_the_line() {
    let (count, _owner) = scope("counter", || Reactive::new("count", 1_u32));

    let message = crate::panic_message(|| count.with(|now| count.set(now + 1)));

    assert_eq!(
        message,
        "the value `count` was written at crates/reactive-values/tests/stamps.rs:30 while it was being read"
    );
}

#[test]
fn a_derived_value_gives_the_newest_stamp_among_the_values_its_last_run_read() {
    let ((first, second, unread, sum), _owner) = scope("sums", || {
        let first = Reactive::new("first", 1_u32);
        let second = Reactive::new("second", 2_u32);
        let unread = Reactive::new("unread", 3_u32);
        let sum = reactive_values::derived("sum", move || first.get() + second.get());
        (first, second, unread, sum)
    });
    second.set(20);
    first.set(10);
    unread.set(30);

    assert_eq!(sum.get(), 30);
    assert_eq!(sum.newest_read_stamp(), 3);
}

#[test]
fn a_write_compared_in_place_builds_and_stamps_the_value_only_when_it_differs() {
    let (words, _owner) = scope("words", || Reactive::new("words", String::from("kept")));
    let kept = "kept";
    let mut built = 0;

    words.set_when_changed(
        |held| held == kept,
        || {
            built += 1;
            kept.to_owned()
        },
    );

    assert_eq!((built, revision(), words.changed_at()), (0, 1, 1));

    let changed = "changed";
    words.set_when_changed(
        |held| held == changed,
        || {
            built += 1;
            changed.to_owned()
        },
    );

    assert_eq!((built, revision(), words.changed_at()), (1, 2, 2));
    assert_eq!(words.get_untracked_for_kit(), "changed");
}

#[test]
fn a_write_compared_in_place_while_the_value_is_being_read_names_the_value_and_the_line() {
    let (count, _owner) = scope("counter", || Reactive::new("count", 1_u32));

    let message = crate::panic_message(|| count.with(|_| count.set_when_changed(|_| true, || 1)));

    assert_eq!(
        message,
        "the value `count` was written at crates/reactive-values/tests/stamps.rs:88 while it was being read"
    );
}

#[test]
fn a_write_compared_in_place_takes_no_stamp_when_the_value_built_equals_the_one_held() {
    let (count, _owner) = scope("counter", || Reactive::new("count", 1_u32));

    count.set_when_changed(|_| false, || 1);

    assert_eq!((revision(), count.changed_at()), (1, 1));
}
