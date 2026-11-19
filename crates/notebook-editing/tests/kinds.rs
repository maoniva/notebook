use notebook_editing::{Edit, LoadedRun, PlannedEdit, Refusal, plan_edit};
use notebook_model::{Kind, NoteBlock};

use crate::support::{BODY, blocks, caret, id, whole_run, written};

const UNCHECKED: Kind = Kind::Checkbox { checked: false };
const CHECKED: Kind = Kind::Checkbox { checked: true };

fn set_kind(first: u8, last: u8, kind: Kind) -> Edit {
    Edit::SetKind {
        first: id(first),
        last: id(last),
        kind,
    }
}

fn set_checked(first: u8, last: u8, checked: bool) -> Edit {
    Edit::SetChecked {
        first: id(first),
        last: id(last),
        checked,
    }
}

fn planned_on(before: &[NoteBlock], edit: &Edit) -> PlannedEdit {
    plan_edit(edit, whole_run(before), caret(1, "", 0)).expect("the edit is planned")
}

fn after(before: &[NoteBlock], planned: &PlannedEdit) -> Vec<(Kind, u8, String)> {
    before
        .iter()
        .map(|old| {
            planned
                .patch
                .put
                .iter()
                .find(|put| put.block.id() == old.block.id())
                .unwrap_or(old)
        })
        .map(|note_block| {
            (
                note_block.block.kind(),
                note_block.block.indent().get(),
                note_block.block.text().to_owned(),
            )
        })
        .collect()
}

fn kinds(written: &[(Kind, u8, &str)]) -> Vec<(Kind, u8, String)> {
    written
        .iter()
        .map(|(kind, depth, text)| (*kind, *depth, (*text).to_owned()))
        .collect()
}

#[test]
fn setting_the_kind_of_blocks_changes_each_block_from_the_first_to_the_last_and_keeps_the_selection()
 {
    let before = blocks(&[
        written((1, 1, 0x40), BODY, "a"),
        written((1, 2, 0x80), BODY, "b"),
        written((1, 3, 0xc0), BODY, "c"),
    ]);

    let planned = planned_on(&before, &set_kind(1, 2, Kind::Numbered));

    assert_eq!(
        after(&before, &planned),
        kinds(&[
            (Kind::Numbered, 0, "a"),
            (Kind::Numbered, 0, "b"),
            (BODY, 0, "c"),
        ])
    );
    assert_eq!(planned.patch.selection, caret(1, "", 0));
    assert_eq!(planned.inverse.put, before[..2]);
    assert_eq!(planned.inverse.remove, []);
}

#[test]
fn setting_the_kind_crosses_notes_and_puts_only_the_blocks_it_changes() {
    let before = blocks(&[
        written((1, 1, 0x40), BODY, "a"),
        written((1, 2, 0x80), Kind::SmallHeading, "b"),
        written((2, 3, 0x40), BODY, "c"),
        written((2, 4, 0x80), BODY, "d"),
    ]);

    let planned = planned_on(&before, &set_kind(2, 3, Kind::SmallHeading));

    assert_eq!(
        planned.patch.put,
        [after_kind(&before[2], Kind::SmallHeading)]
    );
    assert_eq!(planned.inverse.put, [before[2].clone()]);
}

fn after_kind(note_block: &NoteBlock, kind: Kind) -> NoteBlock {
    let mut parts = note_block.block.clone().into_parts();
    parts.kind = kind;
    NoteBlock {
        note: note_block.note,
        block: notebook_model::Block::new(parts).expect("a block"),
    }
}

#[test]
fn a_block_that_becomes_a_list_item_is_lowered_to_keep_the_list_item_rule_with_its_list_items_after_it()
 {
    let before = blocks(&[
        written((1, 1, 0x40), BODY, "first").indented(2),
        written((1, 2, 0x60), BODY, "a"),
        written((1, 3, 0x80), BODY, "b").indented(3),
        written((1, 4, 0xc0), Kind::Bullet, "c").indented(4),
    ]);

    let planned = planned_on(&before, &set_kind(1, 3, Kind::Bullet));

    assert_eq!(
        after(&before, &planned),
        kinds(&[
            (Kind::Bullet, 0, "first"),
            (Kind::Bullet, 0, "a"),
            (Kind::Bullet, 1, "b"),
            (Kind::Bullet, 2, "c"),
        ])
    );
}

#[test]
fn a_checkbox_list_item_given_the_kind_checkbox_keeps_whether_it_is_checked() {
    let before = blocks(&[
        written((1, 1, 0x40), CHECKED, "done"),
        written((1, 2, 0x80), Kind::Bullet, "open"),
    ]);

    let planned = planned_on(&before, &set_kind(1, 2, UNCHECKED));

    assert_eq!(
        after(&before, &planned),
        kinds(&[(CHECKED, 0, "done"), (UNCHECKED, 0, "open")])
    );
}

#[test]
fn checking_checks_every_checkbox_list_item_from_the_first_to_the_last_and_leaves_other_blocks() {
    let before = blocks(&[
        written((1, 1, 0x40), UNCHECKED, "a"),
        written((1, 2, 0x80), BODY, "b"),
        written((1, 3, 0xc0), CHECKED, "c"),
    ]);

    let checked = planned_on(&before, &set_checked(1, 3, true));
    let unchecked = planned_on(&before, &set_checked(3, 3, false));

    assert_eq!(
        after(&before, &checked),
        kinds(&[(CHECKED, 0, "a"), (BODY, 0, "b"), (CHECKED, 0, "c")])
    );
    assert_eq!(checked.patch.put.len(), 1);
    assert_eq!(
        after(&before, &unchecked),
        kinds(&[(UNCHECKED, 0, "a"), (BODY, 0, "b"), (UNCHECKED, 0, "c")])
    );
}

#[test]
fn a_kind_edit_that_changes_nothing_or_names_blocks_out_of_order_or_not_loaded_is_refused() {
    let before = blocks(&[
        written((1, 1, 0x40), BODY, "a"),
        written((1, 2, 0x80), UNCHECKED, "b"),
    ]);
    let refusal = |edit: Edit| plan_edit(&edit, whole_run(&before), caret(1, "", 0)).map(|_| ());

    assert_eq!(
        [
            refusal(set_kind(1, 1, BODY)),
            refusal(set_checked(1, 1, true)),
            refusal(set_checked(2, 2, false)),
            refusal(set_kind(2, 1, BODY)),
            refusal(set_kind(1, 9, BODY)),
        ],
        [
            Err(Refusal::ChangesNothing),
            Err(Refusal::ChangesNothing),
            Err(Refusal::ChangesNothing),
            Err(Refusal::OffTheText),
            Err(Refusal::BlockNotLoaded),
        ]
    );
}

#[test]
fn a_list_item_lowered_at_the_end_of_the_loaded_blocks_needs_the_blocks_after_it() {
    let before = blocks(&[
        written((1, 1, 0x40), BODY, "a"),
        written((1, 2, 0x80), BODY, "b").indented(3),
    ]);
    let run = LoadedRun {
        blocks: &before,
        reaches_start: true,
        reaches_end: false,
    };

    assert_eq!(
        plan_edit(&set_kind(2, 2, Kind::Bullet), run, caret(1, "", 0)).map(|_| ()),
        Err(Refusal::NeighbourNotLoaded)
    );
}
