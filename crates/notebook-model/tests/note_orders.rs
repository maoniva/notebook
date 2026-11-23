use notebook_model::{Id, NoteDates, NoteId, NoteOrder, Time};

const DAY_MILLIS: i64 = 86_400_000;

const fn note(id_byte: u8, created: i64, modified: i64, written: Option<i32>) -> NoteDates {
    let mut bytes = [0; 16];
    bytes[15] = id_byte;
    NoteDates {
        id: NoteId::new(Id::from_bytes(bytes)),
        created: Time::from_unix_millis(created),
        modified: Time::from_unix_millis(modified),
        written,
    }
}

fn sorted(order: NoteOrder, notes: &[NoteDates]) -> Vec<u8> {
    let mut notes = notes.to_vec();
    notes.sort_by(|a, b| order.compare(a, b));
    notes
        .iter()
        .map(|note| note.id.id().to_bytes()[15])
        .collect()
}

#[test]
fn each_note_order_sorts_by_its_own_dates_earliest_first() {
    let notes = [
        note(1, 20_000 * DAY_MILLIS + 5, 20_003 * DAY_MILLIS, None),
        note(2, 20_001 * DAY_MILLIS, 20_001 * DAY_MILLIS, Some(19_000)),
        note(3, 20_002 * DAY_MILLIS, 20_002 * DAY_MILLIS, None),
    ];
    assert_eq!(sorted(NoteOrder::Written, &notes), [2, 1, 3]);
    assert_eq!(sorted(NoteOrder::Created, &notes), [1, 2, 3]);
    assert_eq!(sorted(NoteOrder::Modified, &notes), [2, 3, 1]);
}

#[test]
fn the_written_order_places_a_note_without_a_written_day_by_its_created_day_then_its_created_time_then_its_id()
 {
    let notes = [
        note(4, 20_000 * DAY_MILLIS + 9, 0, None),
        note(3, 20_000 * DAY_MILLIS + 1, 0, Some(20_000)),
        note(2, 20_000 * DAY_MILLIS + 1, 0, None),
        note(1, 20_000 * DAY_MILLIS + 100, 0, Some(20_000)),
    ];
    assert_eq!(sorted(NoteOrder::Written, &notes), [2, 3, 4, 1]);
}

#[test]
fn notes_equal_in_every_date_are_in_the_order_of_their_ids_byte_by_byte() {
    let notes = [note(0xf0, 7, 7, None), note(0x0f, 7, 7, None)];
    for order in [NoteOrder::Written, NoteOrder::Created, NoteOrder::Modified] {
        assert_eq!(sorted(order, &notes), [0x0f, 0xf0]);
    }
}

#[test]
fn a_note_order_is_stored_as_its_fixed_number() {
    let orders = [NoteOrder::Written, NoteOrder::Created, NoteOrder::Modified];
    assert_eq!(orders.map(NoteOrder::stored_number), [0, 1, 2]);
    assert_eq!(
        [0, 1, 2, 3].map(NoteOrder::from_stored_number),
        [
            Some(NoteOrder::Written),
            Some(NoteOrder::Created),
            Some(NoteOrder::Modified),
            None
        ]
    );
    assert_eq!(NoteOrder::default(), NoteOrder::Written);
}
