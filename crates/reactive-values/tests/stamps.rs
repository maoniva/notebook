use reactive_values::{Reactive, revision, scope};

#[test]
fn a_write_stamps_the_value_with_a_new_revision() {
    let (count, _owner) = scope("counter", || Reactive::new("count", 1_u32));
    assert_eq!(revision(), 1);
    assert_eq!(count.changed_at(), 1);

    count.set(2);

    assert_eq!(revision(), 2);
    assert_eq!(count.changed_at(), 2);
    assert_eq!(count.get_untracked(), 2);
}

#[test]
fn a_write_of_an_equal_value_takes_no_stamp() {
    let (count, _owner) = scope("counter", || Reactive::new("count", 1_u32));

    count.set(1);

    assert_eq!(revision(), 1);
    assert_eq!(count.changed_at(), 1);
}
