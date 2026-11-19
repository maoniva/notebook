use notebook_editing::{Edit, FragmentPut, NotePlace, PutNote, Refusal, plan_edit};
use notebook_model::{
    BlockId, Formats, Fragment, FragmentBlock, Indent, Kind, NoteBlock, Selection, Span,
    TextPosition,
};

use crate::support::{
    BODY, at, blocks, caret, id, indent, key, note, span, texts, whole_run, written,
};

fn fragment_block(kind: Kind, depth: u8, text: &str, spans: Vec<Span>) -> FragmentBlock {
    FragmentBlock::new(kind, indent(depth), text.to_owned(), spans).expect("a fragment block")
}

fn put(start: TextPosition, end: TextPosition, blocks: Vec<FragmentBlock>, new: &[u8]) -> Edit {
    Edit::PutFragment(FragmentPut {
        start,
        end,
        fragment: Fragment::new(blocks).expect("a fragment"),
        new_blocks: new.iter().map(|number| id(*number)).collect(),
    })
}

fn kinds_and_indents(put: &[NoteBlock]) -> Vec<(BlockId, Kind, Indent)> {
    put.iter()
        .map(|note_block| {
            let block = &note_block.block;
            (block.id(), block.kind(), block.indent())
        })
        .collect()
}

#[test]
fn a_fragment_of_one_block_goes_into_the_text_at_the_caret_with_its_formats() {
    let before = blocks(&[written((1, 1, 0x80), Kind::LargeHeading, "HEADTAIL")]);
    let selection = caret(1, "HEADTAIL", 4);
    let edit = put(
        at(1, "HEADTAIL", 4),
        at(1, "HEADTAIL", 4),
        vec![fragment_block(
            Kind::Bullet,
            2,
            "-mid-",
            vec![span(1, 4, Formats::BOLD)],
        )],
        &[],
    );

    let planned = plan_edit(&edit, whole_run(&before), selection).expect("a paste is planned");

    assert_eq!(texts(&planned.patch.put), [(id(1), "HEAD-mid-TAIL")]);
    assert_eq!(planned.patch.put[0].block.kind(), Kind::LargeHeading);
    assert_eq!(
        planned.patch.put[0].block.spans(),
        [span(5, 8, Formats::BOLD)]
    );
    assert_eq!(planned.patch.selection, caret(1, "HEAD-mid-TAIL", 9));
    assert_eq!(planned.inverse.put, before);
    assert_eq!(planned.inverse.remove, []);
    assert_eq!(planned.inverse.selection, selection);
}

#[test]
fn a_fragment_of_blocks_splits_the_block_at_the_caret_around_new_blocks_with_their_kinds() {
    let before = blocks(&[
        written((1, 1, 0x40), BODY, "HEADTAIL"),
        written((1, 2, 0x80), BODY, "keep"),
    ]);
    let selection = caret(1, "HEADTAIL", 4);
    let edit = put(
        at(1, "HEADTAIL", 4),
        at(1, "HEADTAIL", 4),
        vec![
            fragment_block(
                Kind::LargeHeading,
                0,
                "Title",
                vec![span(0, 2, Formats::ITALIC)],
            ),
            fragment_block(Kind::Checkbox { checked: true }, 0, "done", Vec::new()),
            fragment_block(Kind::Bullet, 1, "last", vec![span(0, 4, Formats::BOLD)]),
        ],
        &[11, 12],
    );

    let planned = plan_edit(&edit, whole_run(&before), selection).expect("a paste is planned");

    assert_eq!(
        texts(&planned.patch.put),
        [(id(1), "HEADTitle"), (id(11), "done"), (id(12), "lastTAIL")]
    );
    assert_eq!(
        kinds_and_indents(&planned.patch.put),
        [
            (id(1), BODY, indent(0)),
            (id(11), Kind::Checkbox { checked: true }, indent(0)),
            (id(12), Kind::Bullet, indent(1)),
        ]
    );
    assert_eq!(
        planned.patch.put[0].block.spans(),
        [span(4, 6, Formats::ITALIC)]
    );
    assert_eq!(
        planned.patch.put[2].block.spans(),
        [span(0, 4, Formats::BOLD)]
    );
    let keys: Vec<_> = planned.patch.put[1..]
        .iter()
        .map(|note_block| note_block.block.order_key().clone())
        .collect();
    assert_eq!(keys, [key(0x50), key(0x60)]);
    assert!(
        planned
            .patch
            .put
            .iter()
            .all(|note_block| note_block.note == note(1))
    );
    assert_eq!(planned.patch.remove, []);
    assert_eq!(planned.patch.selection, caret(12, "lastTAIL", 4));
    assert_eq!(planned.inverse.put, before[..1]);
    assert_eq!(planned.inverse.remove, [id(11), id(12)]);
    assert_eq!(planned.inverse.selection, selection);
}

#[test]
fn at_a_block_s_start_the_block_takes_the_kind_and_indent_of_the_fragment_s_first_block() {
    let before = blocks(&[
        written((1, 1, 0x40), BODY, "a"),
        written((1, 2, 0x80), BODY, ""),
    ]);
    let edit = put(
        at(2, "", 0),
        at(2, "", 0),
        vec![
            fragment_block(Kind::SmallHeading, 0, "Title", Vec::new()),
            fragment_block(BODY, 0, "", Vec::new()),
        ],
        &[11],
    );

    let planned =
        plan_edit(&edit, whole_run(&before), caret(2, "", 0)).expect("a paste is planned");

    assert_eq!(texts(&planned.patch.put), [(id(2), "Title"), (id(11), "")]);
    assert_eq!(
        kinds_and_indents(&planned.patch.put),
        [
            (id(2), Kind::SmallHeading, indent(0)),
            (id(11), BODY, indent(0))
        ]
    );
    assert_eq!(planned.patch.selection, caret(11, "", 0));
}

#[test]
fn a_fragment_put_over_a_selection_across_notes_lands_in_the_note_at_its_start() {
    let before = blocks(&[
        written((1, 1, 0x40), BODY, "a0"),
        written((1, 2, 0x80), BODY, "a1"),
        written((2, 3, 0x40), BODY, "b0"),
        written((3, 4, 0x40), BODY, "c0"),
        written((3, 5, 0x80), BODY, "c1"),
    ]);
    let selection = Selection {
        anchor: at(4, "c0", 1),
        head: at(2, "a1", 1),
    };
    let edit = put(
        at(2, "a1", 1),
        at(4, "c0", 1),
        vec![
            fragment_block(BODY, 0, "X", Vec::new()),
            fragment_block(Kind::Numbered, 0, "Y", Vec::new()),
        ],
        &[11],
    );

    let planned = plan_edit(&edit, whole_run(&before), selection).expect("a paste is planned");

    assert_eq!(
        texts(&planned.patch.put),
        [(id(2), "aX"), (id(11), "Y"), (id(4), "0")]
    );
    assert_eq!(planned.patch.put[1].note, note(1));
    assert_eq!(planned.patch.remove, [id(3)]);
    assert_eq!(planned.patch.remove_notes, [note(2)]);
    assert_eq!(planned.patch.selection, caret(11, "Y", 1));
    assert_eq!(
        planned.inverse.put_notes,
        [PutNote {
            note: note(2),
            place: NotePlace::After(note(1)),
        }]
    );
    assert_eq!(
        planned.inverse.put,
        [before[1].clone(), before[2].clone(), before[3].clone()]
    );
    assert_eq!(planned.inverse.remove, [id(11)]);
    assert_eq!(planned.inverse.selection, selection);
}

#[test]
fn a_pasted_list_item_deeper_than_the_rule_allows_is_lowered() {
    let before = blocks(&[written((1, 1, 0x40), BODY, "ab")]);
    let edit = put(
        at(1, "ab", 1),
        at(1, "ab", 1),
        vec![
            fragment_block(BODY, 0, "", Vec::new()),
            fragment_block(Kind::Bullet, 4, "deep", Vec::new()),
        ],
        &[11],
    );

    let planned =
        plan_edit(&edit, whole_run(&before), caret(1, "ab", 1)).expect("a paste is planned");

    assert_eq!(
        kinds_and_indents(&planned.patch.put),
        [(id(1), BODY, indent(0)), (id(11), Kind::Bullet, indent(1))]
    );
}

#[test]
fn a_paste_needs_one_new_id_for_each_block_after_the_fragment_s_first() {
    let before = blocks(&[written((1, 1, 0x40), BODY, "ab")]);
    let two_blocks = || {
        vec![
            fragment_block(BODY, 0, "x", Vec::new()),
            fragment_block(BODY, 0, "y", Vec::new()),
        ]
    };

    let planned = |new: &[u8]| {
        plan_edit(
            &put(at(1, "ab", 1), at(1, "ab", 1), two_blocks(), new),
            whole_run(&before),
            caret(1, "ab", 1),
        )
    };

    assert_eq!(planned(&[]).err(), Some(Refusal::NewIdsMissing));
    assert_eq!(planned(&[11, 12]).err(), Some(Refusal::NewIdsMissing));
}
