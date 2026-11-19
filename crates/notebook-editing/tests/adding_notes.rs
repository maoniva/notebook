use notebook_editing::{Edit, LoadedRun, NotePlace, PutNote, Refusal, plan_edit};
use notebook_model::{Block, BlockParts, Kind, NoteBlock, OrderKey};

use crate::support::{BODY, blocks, caret, id, indent, note, whole_run, written};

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
        order_key: OrderKey::between(None, None),
        kind: Kind::Body,
        indent: indent(0),
        text: String::new(),
        spans: Vec::new(),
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
