use notebook_editing::{
    Edit, Landing, LiftedListItem, LoadedRun, Patch, Refusal, lift_list_item, plan_edit,
};
use notebook_model::{Kind, NoteBlock};

use crate::support::{BODY, blocks, caret, id, indent, whole_run, written};

fn applied(before: &[NoteBlock], patch: &Patch) -> Vec<NoteBlock> {
    let mut after: Vec<NoteBlock> = before
        .iter()
        .filter(|old| !patch.put.iter().any(|put| put.block.id() == old.block.id()))
        .cloned()
        .chain(patch.put.iter().cloned())
        .collect();
    after.sort_by(|one, other| one.block.order_key().cmp(other.block.order_key()));
    after
}

const BULLET: Kind = Kind::Bullet;
const NUMBERED: Kind = Kind::Numbered;
const UNCHECKED: Kind = Kind::Checkbox { checked: false };
const CHECKED: Kind = Kind::Checkbox { checked: true };

fn tour() -> Vec<NoteBlock> {
    blocks(&[
        written(
            (1, 1, 0x10),
            BODY,
            "Bold, italic, underlined and struck words.",
        ),
        written((1, 2, 0x20), BULLET, "A bullet point"),
        written((1, 3, 0x30), BULLET, "An indented bullet").indented(1),
        written((1, 4, 0x40), NUMBERED, "First step"),
        written((1, 5, 0x50), NUMBERED, "Second step"),
        written((1, 6, 0x60), UNCHECKED, "An open task"),
        written((1, 7, 0x70), CHECKED, "A finished task").indented(1),
        written((1, 8, 0x80), BODY, "* * *"),
    ])
}

fn outline(blocks: &[NoteBlock]) -> Vec<String> {
    blocks
        .iter()
        .map(|note_block| {
            format!(
                "{}{}",
                " ".repeat(usize::from(note_block.block.indent().get())),
                note_block.block.text()
            )
        })
        .collect()
}

fn lifted(blocks: &[NoteBlock], item: u8) -> LiftedListItem {
    lift_list_item(whole_run(blocks), id(item)).expect("a list item to lift")
}

fn dropped(blocks: &[NoteBlock], edit: &Edit) -> Vec<NoteBlock> {
    let selection = caret(2, "A bullet point", 0);
    let planned = plan_edit(edit, whole_run(blocks), selection).expect("a drop to plan");
    assert_eq!(planned.patch.selection, selection);
    let after = applied(blocks, &planned.patch);
    assert_eq!(applied(&after, &planned.inverse), blocks);
    after
}

#[test]
fn lifting_a_list_item_takes_its_child_blocks_and_each_slot_allows_one_level_past_the_block_before_it()
 {
    let blocks = tour();
    let first = lifted(&blocks, 2);
    let child = lifted(&blocks, 3);
    let deepest = |item: &LiftedListItem, slots: std::ops::RangeInclusive<usize>| {
        slots
            .map(|slot| item.deepest_indent_at(slot).get())
            .collect::<Vec<_>>()
    };
    assert_eq!(first.lifted(), [id(2), id(3)]);
    assert_eq!(
        first.others().collect::<Vec<_>>(),
        [id(4), id(5), id(6), id(7)]
    );
    assert_eq!((first.origin(), first.indent()), (0, indent(0)));
    assert_eq!(deepest(&first, 0..=4), [1, 1, 1, 1, 2]);
    assert_eq!(child.lifted(), [id(3)]);
    assert_eq!((child.origin(), deepest(&child, 0..=1)), (1, vec![1, 1]));
    assert_eq!(lift_list_item(whole_run(&blocks), id(1)), None);
    assert_eq!(lift_list_item(whole_run(&blocks), id(8)), None);
}

#[test]
fn dropping_a_list_item_below_another_moves_it_with_its_child_blocks_and_keeps_every_id() {
    let blocks = tour();
    let edit = lifted(&blocks, 2)
        .landing_edit(2, indent(0))
        .expect("a drop that moves");
    assert_eq!(
        edit,
        Edit::MoveListItem {
            item: id(2),
            landing: Landing::Before(id(6)),
            indent: indent(0),
        }
    );
    let after = dropped(&blocks, &edit);
    assert_eq!(
        outline(&after),
        [
            "Bold, italic, underlined and struck words.",
            "First step",
            "Second step",
            "A bullet point",
            " An indented bullet",
            "An open task",
            " A finished task",
            "* * *",
        ]
    );
    let ids = |blocks: &[NoteBlock]| {
        let mut ids: Vec<_> = blocks
            .iter()
            .map(|note_block| note_block.block.id())
            .collect();
        ids.sort();
        ids
    };
    assert_eq!(ids(&after), ids(&blocks));
}

#[test]
fn a_sideways_drop_indents_the_lifted_blocks_together_clamped_to_the_slot_and_a_drop_where_it_started_is_no_edit()
 {
    let blocks = tour();
    let first = lifted(&blocks, 2);
    assert_eq!(first.landing_edit(0, indent(0)), None);
    assert_eq!(
        first.landing_edit(0, indent(3)),
        Some(Edit::MoveListItem {
            item: id(2),
            landing: Landing::Before(id(4)),
            indent: indent(1),
        })
    );
    let deepest = dropped(&blocks, &first.landing_edit(4, indent(8)).expect("a drop"));
    assert_eq!(
        outline(&deepest[5..]),
        ["  A bullet point", "   An indented bullet", "* * *"]
    );
    let back = dropped(
        &deepest,
        &Edit::MoveListItem {
            item: id(2),
            landing: Landing::InPlace,
            indent: indent(0),
        },
    );
    assert_eq!(
        outline(&back[5..]),
        ["A bullet point", " An indented bullet", "* * *"]
    );
}

#[test]
fn levels_stop_where_the_deepest_child_block_would_pass_eight() {
    let blocks = blocks(&[
        written((1, 1, 0x10), BODY, "deep").indented(6),
        written((1, 2, 0x20), BULLET, "head"),
        written((1, 3, 0x30), BULLET, "child").indented(1),
        written((1, 4, 0x40), BODY, "grandchild").indented(2),
    ]);
    let head = lifted(&blocks, 2);
    assert_eq!(head.deepest_indent_at(0), indent(6));
    let after = dropped(&blocks, &head.landing_edit(0, indent(8)).expect("a drop"));
    assert_eq!(
        outline(&after),
        [
            "      deep",
            "      head",
            "       child",
            "        grandchild"
        ]
    );
}

#[test]
fn a_list_that_reaches_past_the_loaded_blocks_of_its_note_is_not_lifted() {
    let seven = blocks(&[
        written((1, 1, 0x10), BODY, "intro"),
        written((1, 2, 0x20), BULLET, "A"),
        written((1, 3, 0x30), BULLET, "a1").indented(1),
        written((1, 4, 0x40), BULLET, "B"),
        written((1, 5, 0x50), BULLET, "C"),
    ]);
    let first_four = LoadedRun {
        blocks: &seven[..4],
        reaches_start: true,
        reaches_end: false,
    };
    let last_four = LoadedRun {
        blocks: &seven[1..],
        reaches_start: false,
        reaches_end: true,
    };
    assert_eq!(lift_list_item(first_four, id(2)), None);
    assert_eq!(lift_list_item(first_four, id(4)), None);
    assert_eq!(lift_list_item(last_four, id(5)), None);
    assert!(lift_list_item(whole_run(&seven), id(5)).is_some());
}

#[test]
fn a_move_that_lands_among_the_blocks_moved_or_outside_their_note_is_refused() {
    let blocks = tour();
    let selection = caret(2, "A bullet point", 0);
    let landing_at = |landing| Edit::MoveListItem {
        item: id(2),
        landing,
        indent: indent(0),
    };
    let refusal = |landing| plan_edit(&landing_at(landing), whole_run(&blocks), selection).err();
    assert_eq!(refusal(Landing::Before(id(3))), Some(Refusal::NoLanding));
    assert_eq!(refusal(Landing::After(id(2))), Some(Refusal::NoLanding));
    assert_eq!(refusal(Landing::Before(id(9))), Some(Refusal::NoLanding));
    assert_eq!(refusal(Landing::InPlace), Some(Refusal::ChangesNothing));
    assert_eq!(
        refusal(Landing::Before(id(4))),
        Some(Refusal::ChangesNothing)
    );
}
