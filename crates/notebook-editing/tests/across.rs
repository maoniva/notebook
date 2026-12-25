use notebook_editing::{Edit, LoadedRun, NotePlace, PutNote, Refusal, plan_edit};
use notebook_model::{Formats, Kind, TextPosition, TextSelection};

use crate::support::{BODY, at, blocks, caret, id, indent, note, span, texts, whole_run, written};

fn replaced(start: TextPosition, end: TextPosition, typed: &str) -> Edit {
    Edit::ReplaceAcross {
        start,
        end,
        text: typed.to_owned(),
        formats: Formats::NONE,
    }
}

const fn selected(anchor: TextPosition, head: TextPosition) -> TextSelection {
    TextSelection { anchor, head }
}

#[test]
fn a_replace_across_blocks_keeps_the_first_block_with_the_text_around_the_range_and_removes_the_rest()
 {
    let before = blocks(&[
        written((1, 1, 0x20), BODY, "a0"),
        written((1, 2, 0x40), BODY, "a1"),
        written((1, 3, 0x60), BODY, "a2"),
        written((1, 4, 0x80), BODY, "a3"),
    ]);
    let selection = selected(at(3, "a2", 1), at(1, "a0", 1));

    let planned = plan_edit(
        &replaced(at(1, "a0", 1), at(3, "a2", 1), "X"),
        whole_run(&before),
        selection,
    )
    .expect("a replace across blocks is planned");

    assert_eq!(texts(&planned.patch.put), [(id(1), "aX2")]);
    assert_eq!(planned.patch.remove, [id(2), id(3)]);
    assert_eq!(planned.patch.selection, caret(1, "aX2", 2));
    assert_eq!(planned.inverse.put, before[..3]);
    assert_eq!(planned.inverse.selection, selection);
}

fn three_notes() -> Vec<notebook_model::NoteBlock> {
    blocks(&[
        written((1, 1, 0x40), BODY, "a0"),
        written((1, 2, 0x80), BODY, "a1"),
        written((2, 3, 0x40), BODY, "b0"),
        written((2, 4, 0x80), BODY, "b1"),
        written((2, 5, 0xc0), BODY, "b2"),
        written((3, 6, 0x40), BODY, "c0"),
        written((3, 7, 0x80), BODY, "c1"),
    ])
}

#[test]
fn a_delete_across_notes_removes_the_notes_between_and_keeps_the_end_notes_apart() {
    let before = three_notes();
    let selection = selected(at(7, "c1", 1), at(1, "a0", 1));

    let planned = plan_edit(
        &replaced(at(1, "a0", 1), at(7, "c1", 1), ""),
        whole_run(&before),
        selection,
    )
    .expect("a delete across notes is planned");

    assert_eq!(texts(&planned.patch.put), [(id(1), "a"), (id(7), "1")]);
    assert_eq!(planned.patch.remove, [id(2), id(3), id(4), id(5), id(6)]);
    assert_eq!(planned.patch.remove_notes, [note(2)]);
    assert_eq!(planned.patch.put_notes, []);
    assert_eq!(planned.patch.selection, caret(1, "a", 1));
    assert_eq!(
        planned.inverse.put_notes,
        [PutNote {
            note: note(2),
            place: NotePlace::After(note(1)),
        }]
    );
    assert_eq!(planned.inverse.put, before);
    assert_eq!(planned.inverse.remove, []);
    assert_eq!(planned.inverse.remove_notes, []);
    assert_eq!(planned.inverse.selection, selection);
}

#[test]
fn typing_over_a_range_from_the_start_of_a_note_removes_that_note_and_types_into_the_end_note() {
    let before = three_notes();

    let planned = plan_edit(
        &replaced(at(1, "a0", 0), at(4, "b1", 1), "X"),
        whole_run(&before),
        selected(at(1, "a0", 0), at(4, "b1", 1)),
    )
    .expect("typing across notes is planned");

    assert_eq!(texts(&planned.patch.put), [(id(4), "X1")]);
    assert_eq!(planned.patch.remove, [id(1), id(2), id(3)]);
    assert_eq!(planned.patch.remove_notes, [note(1)]);
    assert_eq!(planned.patch.selection, caret(4, "X1", 1));
    assert_eq!(
        planned.inverse.put_notes,
        [PutNote {
            note: note(1),
            place: NotePlace::Before(note(2)),
        }]
    );
    assert_eq!(planned.inverse.put, before[..4]);
}

#[test]
fn a_range_over_whole_notes_keeps_the_first_with_one_block_for_the_caret_and_removes_the_rest() {
    let before = three_notes();

    let planned = plan_edit(
        &replaced(at(1, "a0", 0), at(7, "c1", 2), "X"),
        whole_run(&before),
        selected(at(1, "a0", 0), at(7, "c1", 2)),
    )
    .expect("a replace over whole notes is planned");

    assert_eq!(texts(&planned.patch.put), [(id(1), "X")]);
    assert_eq!(
        planned.patch.remove,
        [id(2), id(3), id(4), id(5), id(6), id(7)]
    );
    assert_eq!(planned.patch.remove_notes, [note(2), note(3)]);
    assert_eq!(planned.patch.selection, caret(1, "X", 1));
    assert_eq!(
        planned.inverse.put_notes,
        [
            PutNote {
                note: note(2),
                place: NotePlace::After(note(1)),
            },
            PutNote {
                note: note(3),
                place: NotePlace::After(note(2)),
            },
        ]
    );
    assert_eq!(planned.inverse.put, before);
}

#[test]
fn a_range_to_the_end_of_a_note_removes_that_note_when_the_first_note_keeps_text() {
    let before = three_notes();

    let planned = plan_edit(
        &replaced(at(2, "a1", 1), at(5, "b2", 2), ""),
        whole_run(&before),
        selected(at(2, "a1", 1), at(5, "b2", 2)),
    )
    .expect("a delete to the end of a note is planned");

    assert_eq!(texts(&planned.patch.put), [(id(2), "a")]);
    assert_eq!(planned.patch.remove, [id(3), id(4), id(5)]);
    assert_eq!(planned.patch.remove_notes, [note(2)]);
    assert_eq!(planned.patch.selection, caret(2, "a", 1));
}

#[test]
fn the_end_note_s_kept_block_becomes_its_first_and_a_list_item_there_keeps_its_indent() {
    let before = blocks(&[
        written((1, 1, 0x40), BODY, "a0"),
        written((2, 2, 0x40), BODY, "b0"),
        written((2, 3, 0x80), Kind::Bullet, "b1").indented(1),
    ]);

    let planned = plan_edit(
        &replaced(at(1, "a0", 1), at(3, "b1", 1), ""),
        whole_run(&before),
        selected(at(1, "a0", 1), at(3, "b1", 1)),
    )
    .expect("a delete across notes is planned");

    let kept = &planned.patch.put[1].block;
    assert_eq!((kept.id(), kept.text()), (id(3), "1"));
    assert_eq!((kept.kind(), kept.indent()), (Kind::Bullet, indent(1)));
    assert_eq!(planned.inverse.put, before);
}

#[test]
fn the_kept_block_keeps_the_formats_around_the_range_and_the_typed_text_takes_its_own() {
    let before = blocks(&[
        written((1, 1, 0x40), BODY, "ab").with_spans(vec![span(0, 2, Formats::BOLD)]),
        written((1, 2, 0x80), BODY, "cd").with_spans(vec![span(0, 2, Formats::ITALIC)]),
    ]);
    let edit = Edit::ReplaceAcross {
        start: at(1, "ab", 1),
        end: at(2, "cd", 1),
        text: "X".to_owned(),
        formats: Formats::HIGHLIGHT,
    };

    let planned = plan_edit(&edit, whole_run(&before), caret(1, "ab", 1)).expect("a replace");

    let kept = &planned.patch.put[0].block;
    assert_eq!(kept.text(), "aXd");
    assert_eq!(
        kept.spans(),
        [
            span(0, 1, Formats::BOLD),
            span(1, 2, Formats::HIGHLIGHT),
            span(2, 3, Formats::ITALIC),
        ]
    );
}

#[test]
fn a_range_that_ends_before_it_starts_or_needs_a_block_that_is_not_loaded_is_refused() {
    let before = three_notes();
    let plan =
        |edit: &Edit, run: LoadedRun<'_>| plan_edit(edit, run, caret(1, "a0", 0)).map(|_| ());
    let partly_loaded = LoadedRun {
        blocks: &before[1..6],
        reaches_start: false,
        reaches_end: false,
    };

    assert_eq!(
        plan(
            &replaced(at(4, "b1", 1), at(1, "a0", 1), ""),
            whole_run(&before)
        ),
        Err(Refusal::OffTheText)
    );
    assert_eq!(
        plan(
            &replaced(at(1, "a0", 1), at(4, "b1", 1), "a\nb"),
            whole_run(&before)
        ),
        Err(Refusal::TextNotAllowed)
    );
    assert_eq!(
        plan(&replaced(at(1, "a0", 1), at(4, "b1", 1), ""), partly_loaded),
        Err(Refusal::BlockNotLoaded)
    );
    assert_eq!(
        plan(&replaced(at(3, "b0", 0), at(6, "c0", 2), ""), partly_loaded),
        Err(Refusal::NeighbourNotLoaded)
    );
}
