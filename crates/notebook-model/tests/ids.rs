use notebook_model::{BlockId, Id, IdTextError, NewIds, NoteId, Time};

const TIME: Time = Time::from_unix_millis(0x0190_1234_5678);
const RANDOM: [u8; 10] = [0xff; 10];

#[test]
fn an_id_is_a_version_7_uuid_from_the_time_and_random_bytes_passed_in() {
    let id = Id::new(TIME, RANDOM);
    assert_eq!(
        id.to_bytes(),
        [
            0x01, 0x90, 0x12, 0x34, 0x56, 0x78, 0x7f, 0xff, 0xbf, 0xff, 0xff, 0xff, 0xff, 0xff,
            0xff, 0xff
        ]
    );
}

#[test]
fn the_same_time_and_random_bytes_make_the_same_id() {
    assert_eq!(Id::new(TIME, RANDOM), Id::new(TIME, RANDOM));
    assert_ne!(Id::new(TIME, RANDOM), Id::new(TIME, [0; 10]));
}

#[test]
fn ids_made_one_after_another_sort_by_time() {
    let earlier = Id::new(TIME, RANDOM);
    let later = Id::new(Time::from_unix_millis(0x0190_1234_5679), [0; 10]);
    assert!(earlier < later);
}

#[test]
fn an_id_comes_back_from_its_bytes() {
    let bytes = Id::new(TIME, RANDOM).to_bytes();
    assert_eq!(Id::from_bytes(bytes).to_bytes(), bytes);
    assert_eq!(BlockId::new(Id::from_bytes(bytes)).id().to_bytes(), bytes);
    assert_eq!(
        NoteId::new(Id::from_bytes(bytes)).id(),
        Id::from_bytes(bytes)
    );
}

#[test]
fn an_id_is_written_as_a_uuid() {
    assert_eq!(
        Id::new(TIME, RANDOM).to_string(),
        "01901234-5678-7fff-bfff-ffffffffffff"
    );
    assert_eq!(
        BlockId::new(Id::new(TIME, [0; 10])).to_string(),
        "01901234-5678-7000-8000-000000000000"
    );
}

#[test]
fn an_id_says_the_time_it_was_made() {
    assert_eq!(Id::new(TIME, RANDOM).time(), TIME);
}

#[test]
fn of_two_ids_of_one_millisecond_the_one_with_smaller_random_bytes_sorts_first() {
    let smaller = Id::new(TIME, [0; 10]);
    let larger = Id::new(TIME, [0, 0, 0, 0, 0, 0, 0, 0, 0, 1]);
    assert!(smaller < larger);
    assert!(BlockId::new(smaller) < BlockId::new(larger));
}

#[test]
fn an_id_made_at_a_time_before_the_epoch_is_made_at_the_epoch() {
    assert_eq!(
        Id::new(Time::from_unix_millis(-1), [0; 10]).to_bytes(),
        [0, 0, 0, 0, 0, 0, 0x70, 0, 0x80, 0, 0, 0, 0, 0, 0, 0]
    );
}

#[test]
fn an_id_is_read_back_from_its_text_form() {
    let id: Result<Id, IdTextError> = "0190a4b2-6c00-7000-8000-000000000001".parse();
    assert_eq!(
        id.map(Id::to_bytes),
        Ok([
            0x01, 0x90, 0xa4, 0xb2, 0x6c, 0x00, 0x70, 0x00, 0x80, 0x00, 0x00, 0x00, 0x00, 0x00,
            0x00, 0x01
        ])
    );
    assert_eq!(
        id.map(|id| id.to_string()),
        Ok("0190a4b2-6c00-7000-8000-000000000001".to_owned())
    );
}

#[test]
fn an_id_text_in_upper_case_of_the_wrong_length_or_with_a_hyphen_out_of_place_is_refused() {
    for text in [
        "0190A4B2-6C00-7000-8000-000000000001",
        "0190a4b2-6c00-7000-8000-00000000001",
        "0190a4b2-6c00-7000-8000-0000000000001",
        "0190a4b26-c00-7000-8000-000000000001",
        "0190a4b2-6c00-7000-8000-00000000000g",
        "",
    ] {
        assert_eq!(text.parse::<Id>(), Err(IdTextError), "{text:?}");
    }
}

#[test]
fn the_time_since_an_earlier_time_is_to_the_millisecond_and_zero_since_a_later_one() {
    let earlier = Time::from_unix_millis(1000);
    let later = Time::from_unix_millis(1499);

    assert_eq!(later.since(earlier), std::time::Duration::from_millis(499));
    assert_eq!(earlier.since(later), std::time::Duration::ZERO);
}

#[test]
fn new_ids_from_one_seed_are_the_same_on_each_run_and_differ_from_each_other() {
    let mut new_ids = NewIds::new(7);
    let mut run_again = NewIds::new(7);
    let (first, second) = (new_ids.note_id(TIME), new_ids.note_id(TIME));

    assert_eq!(
        [first, second],
        [run_again.note_id(TIME), run_again.note_id(TIME)]
    );
    assert_ne!(first, second);
    assert_ne!(NewIds::new(8).note_id(TIME), first);
}

#[test]
fn new_ids_numbered_in_order_sort_as_they_were_made_at_one_time() {
    let mut new_ids = NewIds::numbered_in_order();
    let made: Vec<Id> = (0..300).map(|_| new_ids.block_id(TIME).id()).collect();

    assert!(made.is_sorted());
    assert_eq!(made[0], Id::new(TIME, [0, 0, 0, 0, 0, 0, 0, 0, 0, 1]));
}
