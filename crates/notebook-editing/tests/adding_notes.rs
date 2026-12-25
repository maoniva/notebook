use notebook_editing::{Edit, LoadedRun, NotePlace, PutNote, Refusal, plan_edit};
use notebook_model::{Block, BlockParts, Kind, NoteBlock};

use crate::support::{BODY, blocks, caret, id, indent, key, note, whole_run, written};

fn added(new_note: u8, new_block: u8) -> Edit {
    Edit::AddNote {
        note: note(new_note),
        block: id(new_block),
    }
}

#[test]
fn adding_a_note_puts_a_note_at_the_end_with_one_empty_body_block_and_the_caret_in_it() {
    let before = blocks(&[
        written((1, 1, 0x40), BODY, "a0"),
        written((2, 2, 0x40), BODY, "b0"),
    ]);
    let selection = caret(1, "a0", 2);

    let planned = plan_edit(&added(3, 3), whole_run(&before), selection)
        .expect("a note is added at the end of a notebook whose end is loaded");

    assert_eq!(
        planned.patch.put_notes,
        [PutNote {
            note: note(3),
            place: NotePlace::AtEnd,
        }]
    );
    let empty_body = Block::new(BlockParts {
        id: id(3),
        order_key: key(0x80),
        kind: Kind::Body,
        indent: indent(0),
        text: String::new(),
        spans: Vec::new(),
        sources: Vec::new(),
        annotations: Vec::new(),
    })
    .expect("an empty body block");
    assert_eq!(
        planned.patch.put,
        [NoteBlock {
            note: note(3),
            block: empty_body,
        }]
    );
    assert_eq!(planned.patch.remove, []);
    assert_eq!(planned.patch.remove_notes, []);
    assert_eq!(planned.patch.selection, caret(3, "", 0));

    assert_eq!(planned.inverse.put_notes, []);
    assert_eq!(planned.inverse.put, []);
    assert_eq!(planned.inverse.remove, [id(3)]);
    assert_eq!(planned.inverse.remove_notes, [note(3)]);
    assert_eq!(planned.inverse.selection, selection);
}

#[test]
fn adding_a_note_to_a_notebook_with_no_note_puts_its_first_note() {
    let planned = plan_edit(&added(1, 1), whole_run(&[]), caret(9, "", 0))
        .expect("a note is added to an empty notebook");

    assert_eq!(planned.patch.put_notes[0].place, NotePlace::AtEnd);
    assert_eq!(planned.patch.put[0].note, note(1));
    assert_eq!(planned.patch.selection, caret(1, "", 0));
}

#[test]
fn adding_a_note_is_refused_when_the_end_of_the_notebook_is_not_loaded() {
    let before = blocks(&[written((1, 1, 0x40), BODY, "a0")]);
    let run = LoadedRun {
        blocks: &before,
        reaches_start: true,
        reaches_end: false,
    };

    assert_eq!(
        plan_edit(&added(2, 2), run, caret(1, "a0", 0)),
        Err(Refusal::NeighbourNotLoaded)
    );
}

fn removed(gone: u8) -> Edit {
    Edit::RemoveNote { note: note(gone) }
}

#[test]
fn removing_a_note_whose_start_or_end_is_not_loaded_is_refused() {
    let before = blocks(&[
        written((1, 1, 0x40), BODY, "a0"),
        written((2, 2, 0x40), BODY, "b0"),
    ]);
    let run = |reaches_start, reaches_end| LoadedRun {
        blocks: &before,
        reaches_start,
        reaches_end,
    };
    let planned = |gone, run| plan_edit(&removed(gone), run, caret(1, "a0", 0)).map(|_| ());

    assert_eq!(
        [
            planned(1, run(false, true)),
            planned(2, run(true, false)),
            planned(1, run(true, false)),
            planned(2, run(false, true)),
        ],
        [
            Err(Refusal::NeighbourNotLoaded),
            Err(Refusal::NeighbourNotLoaded),
            Ok(()),
            Ok(()),
        ]
    );
}

#[test]
fn removing_a_note_removes_its_blocks_and_its_inverse_puts_it_back_after_the_note_before() {
    let before = blocks(&[
        written((1, 1, 0x40), BODY, "a0"),
        written((2, 2, 0x40), BODY, ""),
        written((2, 3, 0x80), BODY, ""),
        written((3, 4, 0x40), BODY, "c0"),
    ]);
    let selection = caret(1, "a0", 2);

    let planned = plan_edit(&removed(2), whole_run(&before), selection).expect("a note removed");

    assert_eq!(planned.patch.put_notes, []);
    assert_eq!(planned.patch.put, []);
    assert_eq!(planned.patch.remove, [id(2), id(3)]);
    assert_eq!(planned.patch.remove_notes, [note(2)]);
    assert_eq!(planned.patch.selection, selection);
    assert_eq!(
        planned.inverse.put_notes,
        [PutNote {
            note: note(2),
            place: NotePlace::After(note(1)),
        }]
    );
    assert_eq!(planned.inverse.put, before[1..3]);
    assert_eq!(planned.inverse.remove, []);
    assert_eq!(planned.inverse.remove_notes, []);
    assert_eq!(planned.inverse.selection, selection);
}

#[test]
fn the_inverse_of_removing_the_first_note_puts_it_back_before_the_next_note() {
    let before = blocks(&[
        written((1, 1, 0x40), BODY, ""),
        written((2, 2, 0x40), BODY, "b0"),
    ]);

    let planned =
        plan_edit(&removed(1), whole_run(&before), caret(2, "b0", 0)).expect("a note removed");

    assert_eq!(
        planned.inverse.put_notes,
        [PutNote {
            note: note(1),
            place: NotePlace::Before(note(2)),
        }]
    );
}

#[test]
fn the_inverse_of_removing_the_only_note_puts_it_back_at_the_end() {
    let before = blocks(&[written((1, 1, 0x40), BODY, "")]);

    let planned =
        plan_edit(&removed(1), whole_run(&before), caret(1, "", 0)).expect("a note removed");

    assert_eq!(
        planned.inverse.put_notes,
        [PutNote {
            note: note(1),
            place: NotePlace::AtEnd,
        }]
    );
    assert_eq!(planned.patch.remove, [id(1)]);
}
