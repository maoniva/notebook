use notebook_drawing::ListNumbering;
use notebook_model::{Id, Kind, NoteId, Time};

use crate::blocks::block;

fn note(number: u8) -> NoteId {
    NoteId::new(Id::new(
        Time::from_unix_millis(1_700_000_000_000),
        [number; 10],
    ))
}

fn numbers(blocks: &[(u8, Kind, u8)]) -> Vec<Option<u32>> {
    let mut numbering = ListNumbering::default();
    blocks
        .iter()
        .map(|&(note_number, kind, indent)| {
            numbering.number(note(note_number), &block(kind, indent, ""))
        })
        .collect()
}

const N: Kind = Kind::Numbered;
const B: Kind = Kind::Bullet;
const BODY: Kind = Kind::Body;

#[test]
fn numbered_items_in_a_row_count_up_from_one() {
    assert_eq!(
        numbers(&[(1, N, 0), (1, N, 0), (1, N, 0)]),
        [Some(1), Some(2), Some(3)]
    );
}

#[test]
fn only_numbered_items_have_a_number() {
    assert_eq!(
        numbers(&[
            (1, BODY, 0),
            (1, B, 0),
            (1, Kind::Checkbox { checked: false }, 0)
        ]),
        [None, None, None]
    );
}

#[test]
fn child_blocks_between_two_items_do_not_restart_the_count() {
    assert_eq!(
        numbers(&[
            (1, N, 0),
            (1, BODY, 1),
            (1, B, 1),
            (1, N, 0),
            (1, Kind::LargeHeading, 2),
            (1, N, 0)
        ]),
        [Some(1), None, None, Some(2), None, Some(3)]
    );
}

#[test]
fn each_indent_counts_its_own_items_and_a_shallower_block_restarts_the_deeper_count() {
    assert_eq!(
        numbers(&[
            (1, N, 0),
            (1, N, 1),
            (1, N, 1),
            (1, N, 0),
            (1, N, 1),
            (1, N, 2),
            (1, N, 1),
        ]),
        [
            Some(1),
            Some(1),
            Some(2),
            Some(2),
            Some(1),
            Some(1),
            Some(2)
        ]
    );
}

#[test]
fn a_block_at_the_same_indent_that_is_not_a_list_item_restarts_the_count() {
    assert_eq!(
        numbers(&[(1, N, 0), (1, N, 0), (1, BODY, 0), (1, N, 0)]),
        [Some(1), Some(2), None, Some(1)]
    );
    assert_eq!(
        numbers(&[(1, N, 1), (1, BODY, 1), (1, N, 1)]),
        [Some(1), None, Some(1)]
    );
}

#[test]
fn another_list_item_at_the_same_indent_does_not_restart_the_count() {
    assert_eq!(
        numbers(&[
            (1, N, 0),
            (1, B, 0),
            (1, N, 0),
            (1, Kind::Checkbox { checked: true }, 0),
            (1, N, 0)
        ]),
        [Some(1), None, Some(2), None, Some(3)]
    );
}

#[test]
fn every_note_starts_its_count_again() {
    assert_eq!(
        numbers(&[(1, N, 0), (1, N, 0), (2, N, 0), (2, N, 0)]),
        [Some(1), Some(2), Some(1), Some(2)]
    );
}
