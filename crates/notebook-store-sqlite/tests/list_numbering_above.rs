use notebook_model::{Block, BlockParts, Indent, Kind, ListNumbering, NoteBlock, OrderKey};
use notebook_store::{
    BlocksAround, BlocksRead, BlocksRequest, Direction, NotePart, NoteRequest, PlaceRequest, Save,
    StorageAnswer, StorageRequest,
};

use crate::support::{Asker, block_id, note_id, note_to_put, notebook_to_put};

const N: Kind = Kind::Numbered;
const B: Kind = Kind::Bullet;
const BODY: Kind = Kind::Body;

fn asker_with(notes: &[&[(Kind, u8)]]) -> Asker {
    let mut asker = Asker::open_new();
    let mut save = Save {
        notebooks: vec![notebook_to_put()],
        ..Save::default()
    };
    let mut number = 0;
    for (note, blocks) in (0..).zip(notes) {
        save.notes.push(note_to_put(note));
        let mut order_key: Option<OrderKey> = None;
        for &(kind, indent) in *blocks {
            let key = OrderKey::between(order_key.as_ref(), None);
            order_key = Some(key.clone());
            save.blocks.push(NoteBlock {
                note: note_id(note),
                block: Block::new(BlockParts {
                    id: block_id(number),
                    order_key: key,
                    kind,
                    indent: Indent::new(indent).expect("an indent"),
                    text: String::new(),
                    spans: vec![],
                    sources: Vec::new(),
                    annotations: Vec::new(),
                })
                .expect("a block"),
            });
            number += 1;
        }
    }
    assert_eq!(
        asker.ask(StorageRequest::Save(Box::new(save))),
        Ok(StorageAnswer::Saved)
    );
    asker
}

fn numbers(list_numbering: &ListNumbering, blocks: &[NoteBlock]) -> Vec<u32> {
    let mut numbering = list_numbering.clone();
    blocks
        .iter()
        .filter_map(|note_block| numbering.number(note_block.note, &note_block.block))
        .collect()
}

fn numbers_read_from(asker: &mut Asker, note: u32, order: u64, count: u32) -> Vec<u32> {
    let request = PlaceRequest {
        note_order: notebook_model::NoteOrder::Created,
        note: note_id(note),
        order,
        blocks_before: 0,
        blocks_after: count,
    };
    match asker.ask(StorageRequest::ReadAround(request)) {
        Ok(StorageAnswer::BlocksAround(BlocksAround {
            blocks,
            list_numbering,
            ..
        })) => numbers(&list_numbering, &blocks),
        other => panic!("the blocks around the place are read, not {other:?}"),
    }
}

#[test]
fn a_read_inside_a_list_numbers_its_items_on_from_the_items_above_it() {
    let mut asker = asker_with(&[&[(BODY, 0), (N, 0), (N, 0), (B, 0), (N, 0), (N, 0), (N, 0)]]);
    assert_eq!(numbers_read_from(&mut asker, 0, 5, 2), [4, 5]);
}

#[test]
fn a_read_inside_nested_lists_numbers_each_indent_on_from_its_own_items() {
    let mut asker = asker_with(&[&[
        (N, 0),
        (N, 1),
        (N, 0),
        (N, 1),
        (N, 2),
        (N, 1),
        (N, 2),
        (BODY, 3),
        (N, 2),
        (N, 1),
        (N, 0),
    ]]);
    assert_eq!(numbers_read_from(&mut asker, 0, 8, 3), [2, 3, 3]);
}

#[test]
fn a_body_block_above_restarts_the_count_of_its_indent() {
    let mut asker = asker_with(&[&[
        (N, 0),
        (N, 0),
        (N, 0),
        (BODY, 0),
        (N, 0),
        (N, 0),
        (N, 1),
        (N, 1),
        (Kind::SmallHeading, 1),
        (N, 1),
        (N, 1),
        (N, 0),
    ]]);
    assert_eq!(numbers_read_from(&mut asker, 0, 5, 1), [2]);
    assert_eq!(numbers_read_from(&mut asker, 0, 10, 2), [2, 3]);
}

#[test]
fn a_read_that_starts_at_a_note_s_first_block_counts_from_one() {
    let mut asker = asker_with(&[&[(N, 0), (N, 0), (N, 0)], &[(N, 0), (N, 1), (N, 0)]]);
    assert_eq!(numbers_read_from(&mut asker, 1, 0, 3), [1, 1, 2]);
    assert_eq!(numbers_read_from(&mut asker, 0, 0, 2), [1, 2]);
}

#[test]
fn a_list_longer_than_a_page_of_rows_is_counted_back_to_its_start() {
    let list: Vec<(Kind, u8)> = std::iter::once((BODY, 0))
        .chain(std::iter::repeat_n((N, 0), 600))
        .collect();
    let mut asker = asker_with(&[&list]);
    assert_eq!(numbers_read_from(&mut asker, 0, 550, 3), [550, 551, 552]);
}

fn numbers_of_blocks_read(asker: &mut Asker, request: StorageRequest) -> Vec<u32> {
    match asker.ask(request) {
        Ok(StorageAnswer::Blocks(BlocksRead {
            blocks,
            list_numbering: Some(list_numbering),
        })) => numbers(&list_numbering, &blocks),
        other => panic!("the blocks are read with their list numbering, not {other:?}"),
    }
}

#[test]
fn a_read_backward_and_a_read_of_a_note_s_last_blocks_number_on_from_the_items_above_them() {
    let mut asker = asker_with(&[&[(N, 0), (N, 0), (N, 0), (N, 0), (N, 0), (N, 0)]]);
    let backward = BlocksRequest {
        note_order: notebook_model::NoteOrder::Created,
        from: block_id(4),
        direction: Direction::Backward,
        count: 2,
    };
    assert_eq!(
        numbers_of_blocks_read(&mut asker, StorageRequest::ReadBlocks(backward)),
        [3, 4]
    );
    let last = NoteRequest {
        note: note_id(0),
        part: NotePart::Last(2),
    };
    assert_eq!(
        numbers_of_blocks_read(&mut asker, StorageRequest::ReadNote(last)),
        [5, 6]
    );
}

#[test]
fn a_read_forward_gives_no_list_numbering() {
    let mut asker = asker_with(&[&[(N, 0), (N, 0), (N, 0)]]);
    let forward = BlocksRequest {
        note_order: notebook_model::NoteOrder::Created,
        from: block_id(0),
        direction: Direction::Forward,
        count: 2,
    };
    assert!(matches!(
        asker.ask(StorageRequest::ReadBlocks(forward)),
        Ok(StorageAnswer::Blocks(BlocksRead {
            list_numbering: None,
            ..
        }))
    ));
}
