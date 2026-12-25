use notebook_model::{
    Block, BlockId, BlockParts, Id, Indent, Kind, ListNumbering, NoteBlock, NoteId, OrderKey, Time,
    list_places,
};

const N: Kind = Kind::Numbered;
const B: Kind = Kind::Bullet;
const BODY: Kind = Kind::Body;

fn note_block(note: u8, kind: Kind, indent: u8) -> NoteBlock {
    let id = |number| Id::new(Time::from_unix_millis(1_700_000_000_000), [number; 10]);
    NoteBlock {
        note: NoteId::new(id(note)),
        block: Block::new(BlockParts {
            id: BlockId::new(id(indent)),
            order_key: OrderKey::between(None, None),
            kind,
            indent: Indent::new(indent).expect("an indent from 0 to 8"),
            text: String::new(),
            spans: Vec::new(),
            sources: Vec::new(),
            annotations: Vec::new(),
        })
        .expect("a valid block"),
    }
}

fn item_follows(blocks: &[(u8, Kind, u8)], starts_inside_note: bool) -> Vec<bool> {
    let blocks: Vec<NoteBlock> = blocks
        .iter()
        .map(|&(note, kind, indent)| note_block(note, kind, indent))
        .collect();
    list_places(&blocks, ListNumbering::default(), starts_inside_note)
        .into_iter()
        .map(|place| place.item_follows)
        .collect()
}

#[test]
fn an_item_follows_every_item_of_a_list_but_its_last() {
    assert_eq!(
        item_follows(
            &[(1, BODY, 0), (1, B, 0), (1, N, 1), (1, B, 0), (1, BODY, 0)],
            false
        ),
        [false, true, true, false, false]
    );
}

#[test]
fn an_item_follows_the_child_blocks_between_two_items_and_none_after_the_last() {
    assert_eq!(
        item_follows(
            &[
                (1, B, 0),
                (1, BODY, 1),
                (1, Kind::SmallHeading, 2),
                (1, B, 0),
                (1, BODY, 1),
                (1, BODY, 0),
            ],
            false
        ),
        [true, true, true, false, false, false]
    );
}

#[test]
fn a_block_that_is_no_child_block_ends_the_list() {
    assert_eq!(
        item_follows(
            &[(1, B, 1), (1, BODY, 1), (1, B, 1), (1, BODY, 0), (1, B, 0)],
            false
        ),
        [false, false, false, false, false]
    );
}

#[test]
fn a_list_ends_with_its_note() {
    assert_eq!(
        item_follows(&[(1, B, 0), (2, B, 0), (2, B, 0)], false),
        [false, true, false]
    );
}

#[test]
fn an_indented_body_block_with_the_blocks_above_it_not_given_is_taken_for_a_child_block() {
    let blocks = [(1, BODY, 1), (1, B, 0), (1, BODY, 0)];
    assert_eq!(item_follows(&blocks, true), [true, false, false]);
    assert_eq!(item_follows(&blocks, false), [false, false, false]);
}

#[test]
fn a_numbered_item_holds_its_number() {
    let blocks = [(1, N, 0), (1, N, 0), (1, B, 0)]
        .map(|(note, kind, indent)| note_block(note, kind, indent));
    let numbers: Vec<Option<u32>> = list_places(&blocks, ListNumbering::default(), false)
        .into_iter()
        .map(|place| place.number)
        .collect();
    assert_eq!(numbers, [Some(1), Some(2), None]);
}
