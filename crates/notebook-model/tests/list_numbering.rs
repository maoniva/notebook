use notebook_model::{
    Block, BlockId, BlockParts, Id, Indent, Kind, ListNumbering, ListNumberingAbove, NoteId,
    OrderKey, Time,
};

fn block(kind: Kind, indent: u8, text: &str) -> Block {
    Block::new(BlockParts {
        id: BlockId::new(Id::new(
            Time::from_unix_millis(1_700_000_000_000),
            [indent; 10],
        )),
        order_key: OrderKey::between(None, None),
        kind,
        indent: Indent::new(indent).expect("an indent from 0 to 8"),
        text: text.to_owned(),
        spans: Vec::new(),
        sources: Vec::new(),
        annotations: Vec::new(),
    })
    .expect("a valid block")
}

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
            (1, N, 0),
            (1, Kind::Dash, 0),
            (1, N, 0)
        ]),
        [Some(1), None, Some(2), None, Some(3), None, Some(4)]
    );
}

#[test]
fn every_note_starts_its_count_again() {
    assert_eq!(
        numbers(&[(1, N, 0), (1, N, 0), (2, N, 0), (2, N, 0)]),
        [Some(1), Some(2), Some(1), Some(2)]
    );
}

fn numbers_below(above: &[(Kind, u8)], below: &[(Kind, u8)]) -> Vec<Option<u32>> {
    let mut counting = ListNumberingAbove::new(note(1));
    for &(kind, indent) in above.iter().rev() {
        counting.take_block_above(kind, Indent::new(indent).expect("an indent from 0 to 8"));
    }
    let mut numbering = counting.list_numbering();
    below
        .iter()
        .map(|&(kind, indent)| numbering.number(note(1), &block(kind, indent, "")))
        .collect()
}

#[test]
fn the_numbering_above_a_block_goes_on_counting_the_list_it_is_in() {
    assert_eq!(
        numbers_below(
            &[(BODY, 0), (N, 0), (N, 0), (B, 0), (N, 0)],
            &[(N, 0), (N, 0)]
        ),
        [Some(4), Some(5)]
    );
}

#[test]
fn the_numbering_above_a_block_counts_each_indent_of_nested_lists() {
    let above = [
        (N, 0),
        (N, 1),
        (N, 0),
        (N, 1),
        (N, 2),
        (N, 1),
        (N, 2),
        (BODY, 3),
    ];
    assert_eq!(
        numbers_below(&above, &[(N, 2), (N, 1), (N, 0)]),
        [Some(2), Some(3), Some(3)]
    );
}

#[test]
fn a_block_above_that_is_not_a_list_item_restarts_the_count_at_its_indent() {
    assert_eq!(
        numbers_below(&[(N, 0), (N, 0), (BODY, 0), (N, 0)], &[(N, 0)]),
        [Some(2)]
    );
    assert_eq!(
        numbers_below(
            &[(N, 0), (N, 1), (N, 1), (Kind::SmallHeading, 1), (N, 1)],
            &[(N, 1), (N, 0)]
        ),
        [Some(2), Some(2)]
    );
}

#[test]
fn the_numbering_at_a_note_start_counts_from_one() {
    assert_eq!(numbers_below(&[], &[(N, 0), (N, 1)]), [Some(1), Some(1)]);
}

#[test]
fn the_count_back_is_settled_at_a_body_block_at_indent_zero_and_not_before() {
    let mut counting = ListNumberingAbove::new(note(1));
    let indent = |depth| Indent::new(depth).expect("an indent from 0 to 8");
    counting.take_block_above(N, indent(1));
    counting.take_block_above(BODY, indent(1));
    counting.take_block_above(N, indent(0));
    assert!(!counting.is_settled());
    counting.take_block_above(BODY, indent(0));
    assert!(counting.is_settled());
}

#[test]
fn the_numbering_above_a_block_of_one_note_starts_again_in_the_next() {
    let mut counting = ListNumberingAbove::new(note(1));
    counting.take_block_above(N, Indent::new(0).expect("indent 0"));
    let mut numbering = counting.list_numbering();
    assert_eq!(numbering.number(note(1), &block(N, 0, "")), Some(2));
    assert_eq!(numbering.number(note(2), &block(N, 0, "")), Some(1));
}
