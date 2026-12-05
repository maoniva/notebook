use notebook_editing::{Edit, IndentStep, LoadedRun, PlannedEdit, Refusal, plan_edit};
use notebook_model::{Kind, NoteBlock};

use crate::support::{BODY, blocks, caret, id, whole_run, written};

fn indent(first: u8, last: u8) -> Edit {
    Edit::ChangeIndent {
        first: id(first),
        last: id(last),
        step: IndentStep::Deeper,
    }
}

fn outdent(first: u8, last: u8) -> Edit {
    Edit::ChangeIndent {
        first: id(first),
        last: id(last),
        step: IndentStep::Shallower,
    }
}

fn applied(blocks_now: &mut [NoteBlock], planned: &PlannedEdit) {
    for put in &planned.patch.put {
        let place = blocks_now
            .iter()
            .position(|old| old.block.id() == put.block.id())
            .expect("an indent puts only blocks that are there");
        blocks_now[place] = put.clone();
    }
}

fn indents(blocks_now: &[NoteBlock]) -> Vec<u8> {
    blocks_now
        .iter()
        .map(|note_block| note_block.block.indent().get())
        .collect()
}

#[test]
fn indent_and_outdent_change_each_block_by_one_between_0_and_8_and_keep_the_selection() {
    let mut edited = blocks(&[
        written((1, 1, 0x40), BODY, "a"),
        written((1, 2, 0x60), Kind::LargeHeading, "b"),
        written((1, 3, 0x80), Kind::Numbered, "c"),
    ]);
    let selection = caret(2, "b", 1);
    assert_eq!(
        plan_edit(&outdent(1, 2), whole_run(&edited), selection).map(|_| ()),
        Err(Refusal::ChangesNothing)
    );
    for _ in 0..8 {
        let planned = plan_edit(&indent(1, 2), whole_run(&edited), selection).expect("an indent");
        assert_eq!(
            (planned.patch.selection, planned.inverse.selection),
            (selection, selection)
        );
        applied(&mut edited, &planned);
    }

    assert_eq!(indents(&edited), [8, 8, 0]);
    assert_eq!(
        plan_edit(&indent(1, 2), whole_run(&edited), selection).map(|_| ()),
        Err(Refusal::ChangesNothing)
    );
}

#[test]
fn the_inverse_of_an_indent_puts_back_every_block_it_moved() {
    let before = blocks(&[
        written((1, 1, 0x40), BODY, "a"),
        written((1, 2, 0x60), Kind::Bullet, "b"),
        written((1, 3, 0x80), BODY, "c").indented(1),
    ]);
    let planned =
        plan_edit(&indent(2, 2), whole_run(&before), caret(2, "b", 0)).expect("an indent");
    let mut edited = before.clone();
    applied(&mut edited, &planned);
    assert_eq!(indents(&edited), [0, 1, 2]);

    let inverse = PlannedEdit {
        patch: planned.inverse,
        inverse: planned.patch,
    };
    applied(&mut edited, &inverse);
    assert_eq!(edited, before);
}

#[test]
fn an_indent_across_notes_whose_first_list_items_are_their_first_blocks_changes_nothing() {
    let before = blocks(&[
        written((1, 1, 0x40), Kind::Bullet, "a"),
        written((1, 2, 0x80), Kind::Bullet, "b"),
        written((2, 3, 0x40), Kind::Checkbox { checked: false }, "c"),
        written((2, 4, 0x80), BODY, "d"),
    ]);

    let planned = plan_edit(&indent(1, 4), whole_run(&before), caret(1, "a", 0));

    assert_eq!(planned.map(|_| ()), Err(Refusal::ChangesNothing));
}

#[test]
fn a_list_item_whose_child_blocks_or_block_before_may_not_be_loaded_is_refused() {
    let before = blocks(&[
        written((1, 1, 0x40), Kind::Bullet, "a").indented(1),
        written((1, 2, 0x80), BODY, "b").indented(2),
    ]);
    let run = |reaches_start, reaches_end| LoadedRun {
        blocks: &before,
        reaches_start,
        reaches_end,
    };
    let refusal = |edit: Edit, run| plan_edit(&edit, run, caret(1, "a", 0)).map(|_| ());

    assert_eq!(
        [
            refusal(outdent(1, 1), run(false, false)),
            refusal(indent(1, 1), run(false, true)),
            refusal(outdent(2, 2), run(false, false)),
        ],
        [
            Err(Refusal::NeighbourNotLoaded),
            Err(Refusal::NeighbourNotLoaded),
            Ok(()),
        ]
    );
}

#[test]
fn a_body_block_stays_when_the_list_items_beside_it_cannot_go_deeper() {
    let before = blocks(&[
        written((1, 1, 0x40), BODY, "a"),
        written((1, 2, 0x60), Kind::Bullet, "b").indented(1),
        written((1, 3, 0x80), BODY, "c").indented(1),
        written((2, 4, 0x40), BODY, "d"),
    ]);

    let planned =
        plan_edit(&indent(2, 4), whole_run(&before), caret(2, "b", 0)).expect("an indent");
    let mut edited = before;
    applied(&mut edited, &planned);

    assert_eq!(indents(&edited), [0, 1, 1, 1]);
}
