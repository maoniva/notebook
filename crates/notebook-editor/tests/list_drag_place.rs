use notebook_editing::{LiftedListItem, LoadedRun, lift_list_item};
use notebook_editor::{BlockExtent, DragPointer, ListDragPlace, list_drag_place};
use notebook_model::{
    Block, BlockId, BlockParts, Id, Indent, Kind, NoteBlock, NoteId, OrderKey, Time,
};

pub fn id(number: u8) -> BlockId {
    BlockId::new(Id::new(
        Time::from_unix_millis(1_700_000_000_000),
        [number; 10],
    ))
}

fn indent(depth: u8) -> Indent {
    Indent::new(depth).expect("an indent")
}

pub fn bullets(indents: &[u8]) -> Vec<NoteBlock> {
    list_items(Kind::Bullet, indents)
}

pub fn list_items(kind: Kind, indents: &[u8]) -> Vec<NoteBlock> {
    let mut order_key = None;
    indents
        .iter()
        .zip(1..)
        .map(|(depth, number)| {
            let key = OrderKey::between(order_key.as_ref(), None);
            order_key = Some(key.clone());
            NoteBlock {
                note: NoteId::new(Id::new(Time::from_unix_millis(1_700_000_000_000), [0; 10])),
                block: Block::new(BlockParts {
                    id: id(number),
                    order_key: key,
                    kind,
                    indent: indent(*depth),
                    text: String::new(),
                    spans: Vec::new(),
                    sources: Vec::new(),
                    annotations: Vec::new(),
                })
                .expect("a block"),
            }
        })
        .collect()
}

fn lifted(blocks: &[NoteBlock], item: u8) -> LiftedListItem {
    let run = LoadedRun {
        blocks,
        reaches_start: true,
        reaches_end: true,
    };
    lift_list_item(run, id(item)).expect("a list item to lift")
}

fn extents(spans: &[(i64, i64)]) -> Vec<BlockExtent> {
    spans
        .iter()
        .map(|(top, bottom)| BlockExtent {
            top: *top,
            bottom: *bottom,
        })
        .collect()
}

fn place(gap: usize, depth: u8, lift: i64, shifts: &[i64]) -> ListDragPlace {
    ListDragPlace {
        gap,
        indent: indent(depth),
        lift,
        shifts: shifts.to_vec(),
    }
}

const fn pointer(y: i64, sideways: f32, indent_step: u16) -> DragPointer {
    DragPointer {
        y,
        grab: 10,
        sideways,
        indent_step,
    }
}

#[test]
fn going_down_the_gap_is_after_the_blocks_the_blocks_whose_middle_the_lifted_bottom_has_passed_and_they_slide_up_by_the_item_s_pitch()
 {
    let blocks = bullets(&[0, 1, 0, 0, 0, 1]);
    let item = lifted(&blocks, 1);
    let lifted_extents = extents(&[(100, 127), (130, 157)]);
    let others = extents(&[(160, 187), (190, 217), (220, 247), (250, 277)]);
    let at =
        |y, sideways| list_drag_place(&item, &lifted_extents, &others, pointer(y, sideways, 24));
    assert_eq!(
        [at(110, 0.0), at(126, 0.0), at(127, 0.0), at(158, 0.0)],
        [
            place(0, 0, 0, &[0, 0, 0, 0]),
            place(0, 0, 16, &[0, 0, 0, 0]),
            place(1, 0, 17, &[-60, 0, 0, 0]),
            place(2, 0, 48, &[-60, -60, 0, 0]),
        ]
    );
    let indents = [
        at(158, 11.0),
        at(158, 13.0),
        at(158, 80.0),
        at(158, -50.0),
        at(1000, 200.0),
        at(110, 40.0),
    ]
    .map(|place| place.indent.get());
    assert_eq!(indents, [0, 1, 1, 0, 2, 0]);
}

#[test]
fn going_up_the_gap_is_after_the_blocks_the_blocks_whose_middle_is_still_above_the_lifted_top_and_they_slide_down_by_the_gap_below_the_last()
 {
    let blocks = bullets(&[0, 1, 0]);
    let item = lifted(&blocks, 3);
    let lifted_extents = extents(&[(160, 187)]);
    let others = extents(&[(100, 127), (130, 157)]);
    let places = [170, 155, 125, 90]
        .map(|y| list_drag_place(&item, &lifted_extents, &others, pointer(y, 48.0, 24)));
    assert_eq!(
        places,
        [
            place(2, 2, 0, &[0, 0]),
            place(2, 2, -15, &[0, 0]),
            place(1, 1, -45, &[0, 30]),
            place(0, 0, -80, &[30, 30]),
        ]
    );
}

#[test]
fn going_left_rounds_half_an_indent_away_from_zero_as_going_right_does() {
    let blocks = bullets(&[0, 1, 2]);
    let item = lifted(&blocks, 3);
    let lifted_extents = extents(&[(160, 187)]);
    let others = extents(&[(100, 127), (130, 157)]);
    let indent_at = |sideways, indent_step| {
        list_drag_place(
            &item,
            &lifted_extents,
            &others,
            pointer(170, sideways, indent_step),
        )
        .indent
        .get()
    };
    assert_eq!(
        [-11.0, -12.0, -35.0, -36.0, 12.0].map(|sideways| indent_at(sideways, 24)),
        [2, 1, 1, 0, 2]
    );
    assert_eq!(
        [-14.0, -15.0, -44.0, -45.0].map(|sideways| indent_at(sideways, 30)),
        [2, 1, 1, 0]
    );
}
