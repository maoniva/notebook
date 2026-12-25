use reactive_values::{Derived, GatheredReads, Reactive, Readable, derived, revision, scope};

fn gathered(value: Derived<u32>) -> GatheredReads {
    let mut reads = GatheredReads::default();
    reads.gather(value);
    reads
}

#[test]
fn a_value_read_by_several_derived_values_is_gathered_once_in_each_gathering() {
    let ((left, right, both), _owner) = scope("pair", || {
        let count = Reactive::new("count", 1_u32);
        let other = Reactive::new("other", 1_u32);
        let left = derived("left", move || count.get() + other.get());
        let right = derived("right", move || count.get() * 2);
        let both = derived("both", move || left.get() + right.get());
        (left, right, both)
    });
    both.get();

    let mut first = GatheredReads::default();
    first.gather(both);
    first.gather(right);
    first.gather(left);
    let mut second = GatheredReads::with_room_of(&first);
    second.gather(right);

    assert_eq!(format!("{first:?}"), "GatheredReads(2)");
    assert_eq!(format!("{second:?}"), "GatheredReads(1)");
}

#[test]
fn a_write_to_a_value_read_through_another_derived_value_is_found_without_working_either_out() {
    let ((count, unread, above), _owner) = scope("counter", || {
        let count = Reactive::new("count", 1_u32);
        let unread = Reactive::new("unread", 1_u32);
        let doubled = derived("doubled", move || count.get() * 2);
        let above = derived("above", move || doubled.get() + 1);
        (count, unread, above)
    });
    above.get();
    let reads = gathered(above);

    unread.set(2);
    assert_eq!(reads.newest_stamp(), 1);

    count.set(2);
    assert_eq!(reads.newest_stamp(), 3);
    assert_eq!(above.runs(), 1);
}

#[test]
fn only_what_the_last_run_read_is_gathered() {
    let ((moving, time, place), _owner) = scope("mover", || {
        let moving = Reactive::new("moving", true);
        let time = Reactive::new("time", 1_u32);
        let place = derived("place", move || if moving.get() { time.get() } else { 0 });
        (moving, time, place)
    });
    place.get();
    moving.set(false);
    place.get();
    let reads = gathered(place);

    time.set(2);

    assert_eq!(reads.newest_stamp(), 2);
}

#[test]
fn a_drop_of_a_scope_counts_as_a_change_since_a_derived_value_between_may_be_gone() {
    let ((kept, _kept_count), _owner) = scope("kept", || {
        let count = Reactive::new("count", 1_u32);
        (derived("kept", move || count.get()), count)
    });
    kept.get();
    let reads = gathered(kept);
    let (_, other) = scope("other", || Reactive::new("other", 1_u32));

    drop(other);

    assert_eq!(revision(), 2);
    assert_eq!(reads.newest_stamp(), 2);
}

#[test]
fn two_gatherings_taken_in_turns_over_shared_values_each_find_every_write() {
    let ((count, other, left, right, both), _owner) = scope("pair", || {
        let count = Reactive::new("count", 1_u32);
        let other = Reactive::new("other", 1_u32);
        let left = derived("left", move || count.get() + 1);
        let right = derived("right", move || other.get() + 1);
        let both = derived("both", move || left.get() + right.get());
        (count, other, left, right, both)
    });
    both.get();
    let mut first = GatheredReads::default();
    let mut second = GatheredReads::default();
    first.gather(left);
    second.gather(both);
    first.gather(right);
    second.gather(left);
    first.gather(both);

    count.set(2);
    assert_eq!(first.newest_stamp(), 2);
    assert_eq!(second.newest_stamp(), 2);

    other.set(2);
    assert_eq!(first.newest_stamp(), 3);
    assert_eq!(second.newest_stamp(), 3);
}
