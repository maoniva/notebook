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
