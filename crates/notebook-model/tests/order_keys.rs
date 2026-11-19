use notebook_model::{OrderKey, OrderKeyError};
use proptest::prelude::*;

fn key(bytes: &[u8]) -> OrderKey {
    OrderKey::from_bytes(bytes.to_vec()).expect("a valid order key")
}

fn between(low: Option<&[u8]>, high: Option<&[u8]>) -> Vec<u8> {
    let low = low.map(key);
    let high = high.map(key);
    OrderKey::between(low.as_ref(), high.as_ref())
        .as_bytes()
        .to_vec()
}

#[test]
fn the_first_block_of_a_note_takes_the_middle() {
    assert_eq!(between(None, None), [0x80]);
}

#[test]
fn a_block_at_the_end_of_a_note_is_barely_longer() {
    assert_eq!(between(Some(&[0x80]), None), [0x81]);
    assert_eq!(between(Some(&[0xff]), None), [0xff, 0x80]);
}

#[test]
fn a_block_at_the_start_of_a_note_is_barely_shorter() {
    assert_eq!(between(None, Some(&[0x80])), [0x7f]);
    assert_eq!(between(None, Some(&[0x01])), [0x00, 0x80]);
}

#[test]
fn a_block_between_two_takes_the_midpoint_of_the_gap() {
    assert_eq!(between(Some(&[0x80]), Some(&[0x84])), [0x82]);
    assert_eq!(between(Some(&[0x80]), Some(&[0x81])), [0x80, 0x80]);
    assert_eq!(between(Some(&[0x80, 0x7f]), Some(&[0x81])), [0x80, 0x80]);
    assert_eq!(
        between(Some(&[0x12, 0x34]), Some(&[0x12, 0x36])),
        [0x12, 0x35]
    );
}

#[test]
fn an_order_key_is_never_empty_and_never_ends_in_zero() {
    assert_eq!(OrderKey::from_bytes(vec![]), Err(OrderKeyError::Empty));
    assert_eq!(
        OrderKey::from_bytes(vec![0x80, 0x00]),
        Err(OrderKeyError::EndsInZero)
    );
}

#[test]
#[should_panic(expected = "low must come before high")]
fn between_refuses_neighbours_out_of_order() {
    between(Some(&[0x81]), Some(&[0x80]));
}

fn order_key_bytes() -> impl Strategy<Value = Vec<u8>> {
    (proptest::collection::vec(any::<u8>(), 0..6), 1..=u8::MAX).prop_map(|(mut bytes, last)| {
        bytes.push(last);
        bytes
    })
}

fn in_order(first: Vec<u8>, second: Vec<u8>) -> Option<(Vec<u8>, Vec<u8>)> {
    match first.cmp(&second) {
        std::cmp::Ordering::Less => Some((first, second)),
        std::cmp::Ordering::Equal => None,
        std::cmp::Ordering::Greater => Some((second, first)),
    }
}

proptest! {
    #[test]
    fn a_new_key_fits_between_any_two_neighbours(first in order_key_bytes(), second in order_key_bytes()) {
        let Some((low, high)) = in_order(first, second) else {
            return Ok(());
        };
        let new_key = between(Some(&low), Some(&high));
        prop_assert!(low < new_key, "{low:02x?} < {new_key:02x?}");
        prop_assert!(new_key < high, "{new_key:02x?} < {high:02x?}");
        prop_assert!(OrderKey::from_bytes(new_key).is_ok());
    }

    #[test]
    fn a_new_key_fits_before_and_after_any_key(bytes in order_key_bytes()) {
        let before = between(None, Some(&bytes));
        let after = between(Some(&bytes), None);
        prop_assert!(before < bytes);
        prop_assert!(bytes < after);
        prop_assert!(OrderKey::from_bytes(before).is_ok());
        prop_assert!(OrderKey::from_bytes(after).is_ok());
    }

    #[test]
    fn repeated_inserts_into_one_gap_always_find_room(
        first in order_key_bytes(),
        second in order_key_bytes(),
        towards_low in proptest::collection::vec(any::<bool>(), 1..200),
    ) {
        let Some((mut low, mut high)) = in_order(first, second) else {
            return Ok(());
        };
        for take_low_side in towards_low {
            let new_key = between(Some(&low), Some(&high));
            prop_assert!(low < new_key && new_key < high);
            if take_low_side { high = new_key } else { low = new_key }
        }
    }
}
