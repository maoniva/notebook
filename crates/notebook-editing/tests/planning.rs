use notebook_editing::{Edit, LoadedRun, Refusal, plan_edit};
use notebook_model::{Formats, Kind, TextSelection};

use crate::support::{
    BODY, at, blocks, caret, id, indent, key, note, span, text_offset, texts, whole_run, written,
};

fn typed(block: u8, text: &str, (start, end): (usize, usize), typed: &str) -> Edit {
    Edit::ReplaceText {
        block: id(block),
        start: text_offset(text, start),
        end: text_offset(text, end),
        text: typed.to_owned(),
        formats: Formats::NONE,
    }
}

#[test]
fn typing_replaces_a_range_gives_the_text_its_formats_and_puts_the_caret_after_it() {
    let before = blocks(
        &[written((1, 1, 0x80), BODY, "hello world").with_spans(vec![
            span(0, 5, Formats::BOLD),
            span(6, 11, Formats::ITALIC),
        ])],
    );
    let edit = Edit::ReplaceText {
        block: id(1),
        start: text_offset("hello world", 5),
        end: text_offset("hello world", 5),
        text: "!".to_owned(),
        formats: Formats::BOLD,
    };
    let selection = caret(1, "hello world", 5);

    let planned = plan_edit(&edit, whole_run(&before), selection).expect("typing is planned");

    let put = &planned.patch.put[0].block;
    assert_eq!(put.text(), "hello! world");
    assert_eq!(
        put.spans(),
        [span(0, 6, Formats::BOLD), span(7, 12, Formats::ITALIC)]
    );
    assert_eq!(planned.patch.remove, []);
    assert_eq!(planned.patch.selection, caret(1, "hello! world", 6));
    assert_eq!(planned.inverse.put, before);
    assert_eq!(planned.inverse.selection, selection);
}

#[test]
fn deleting_a_range_drops_its_formats_and_shifts_the_spans_after_it() {
    let before = blocks(&[written((1, 1, 0x80), BODY, "ab word cd").with_spans(vec![
        span(3, 7, Formats::HIGHLIGHT),
        span(8, 10, Formats::BOLD),
    ])]);

    let planned = plan_edit(
        &typed(1, "ab word cd", (4, 7), ""),
        whole_run(&before),
        caret(1, "ab word cd", 7),
    )
    .expect("a deletion is planned");

    let put = &planned.patch.put[0].block;
    assert_eq!(put.text(), "ab w cd");
    assert_eq!(
        put.spans(),
        [span(3, 4, Formats::HIGHLIGHT), span(5, 7, Formats::BOLD)]
    );
    assert_eq!(planned.patch.selection, caret(1, "ab w cd", 4));
}

#[test]
fn typed_text_with_a_line_break_or_a_nul_and_a_range_off_the_text_are_refused() {
    let before = blocks(&[written((1, 1, 0x80), BODY, "ab😀cd")]);
    let selection = caret(1, "ab😀cd", 0);
    let plan = |edit: &Edit| plan_edit(edit, whole_run(&before), selection).map(|_| ());

    assert_eq!(
        plan(&typed(1, "ab😀cd", (0, 0), "a\nb")),
        Err(Refusal::TextNotAllowed)
    );
    assert_eq!(
        plan(&typed(1, "ab😀cd", (0, 0), "a\rb")),
        Err(Refusal::TextNotAllowed)
    );
    assert_eq!(
        plan(&typed(1, "ab😀cd", (0, 0), "a\0b")),
        Err(Refusal::TextNotAllowed)
    );
    let inside_a_character = Edit::ReplaceText {
        block: id(1),
        start: text_offset("abcd", 3),
        end: text_offset("abcd", 3),
        text: "x".to_owned(),
        formats: Formats::NONE,
    };
    assert_eq!(plan(&inside_a_character), Err(Refusal::OffTheText));
    assert_eq!(
        plan(&typed(1, "ab😀cd", (6, 2), "")),
        Err(Refusal::OffTheText)
    );
    assert_eq!(
        plan(&typed(9, "ab", (0, 0), "x")),
        Err(Refusal::BlockNotLoaded)
    );
}

#[test]
fn split_puts_the_tail_in_a_new_block_after_the_caret_s_block_and_moves_the_caret_to_its_start() {
    let before = blocks(&[
        written((1, 1, 0x40), BODY, "a0"),
        written((1, 2, 0x80), BODY, "a1").with_spans(vec![span(0, 2, Formats::BOLD)]),
        written((1, 3, 0xc0), BODY, "a2"),
    ]);
    let split = Edit::SplitBlock {
        at: at(2, "a1", 1),
        new_block: id(7),
    };

    let planned =
        plan_edit(&split, whole_run(&before), caret(2, "a1", 1)).expect("a split is planned");

    assert_eq!(texts(&planned.patch.put), [(id(2), "a"), (id(7), "1")]);
    let [head, tail] = &*planned.patch.put else {
        panic!("a split puts two blocks");
    };
    assert_eq!(head.block.spans(), [span(0, 1, Formats::BOLD)]);
    assert_eq!(tail.block.spans(), [span(0, 1, Formats::BOLD)]);
    assert_eq!(tail.note, note(1));
    assert_eq!(tail.block.order_key(), &key(0xa0));
    assert_eq!(planned.patch.selection, caret(7, "1", 0));
    assert_eq!(planned.inverse.put, [before[1].clone()]);
    assert_eq!(planned.inverse.remove, [id(7)]);
}

#[test]
fn split_in_a_heading_starts_a_body_block_and_a_split_checkbox_list_item_starts_unchecked() {
    let before = blocks(&[
        written((1, 1, 0x40), Kind::LargeHeading, "Title"),
        written((1, 2, 0x80), Kind::Checkbox { checked: true }, "todo").indented(0),
        written((1, 3, 0xc0), Kind::Numbered, "item").indented(1),
    ]);
    let kind_of_new = |block: u8, text: &str, byte: usize| {
        let split = Edit::SplitBlock {
            at: at(block, text, byte),
            new_block: id(7),
        };
        let planned = plan_edit(&split, whole_run(&before), caret(block, text, byte))
            .expect("a split is planned");
        let new = planned
            .patch
            .put
            .iter()
            .find(|put| put.block.id() == id(7))
            .expect("the new block is put");
        (new.block.kind(), new.block.indent())
    };

    assert_eq!(kind_of_new(1, "Title", 5), (BODY, indent(0)));
    assert_eq!(kind_of_new(1, "Title", 2), (BODY, indent(0)));
    assert_eq!(
        kind_of_new(2, "todo", 4),
        (Kind::Checkbox { checked: false }, indent(0))
    );
    assert_eq!(kind_of_new(3, "item", 2), (Kind::Numbered, indent(1)));
}

#[test]
fn split_at_the_start_of_a_block_with_text_puts_an_empty_block_before_it_and_the_caret_stays() {
    let before = blocks(&[
        written((1, 1, 0x40), BODY, "first"),
        written((1, 2, 0x80), Kind::SmallHeading, "Heading"),
    ]);
    let split = Edit::SplitBlock {
        at: at(2, "Heading", 0),
        new_block: id(7),
    };

    let planned =
        plan_edit(&split, whole_run(&before), caret(2, "Heading", 0)).expect("a split is planned");

    assert_eq!(texts(&planned.patch.put), [(id(7), "")]);
    let new = &planned.patch.put[0].block;
    assert_eq!(new.kind(), BODY);
    assert_eq!(new.order_key(), &key(0x60));
    assert_eq!(planned.patch.selection, caret(2, "Heading", 0));
}

#[test]
fn return_in_an_empty_list_item_makes_it_body_at_the_same_indent_without_adding_a_block() {
    let before = blocks(&[
        written((1, 1, 0x40), Kind::Bullet, "x"),
        written((1, 2, 0x80), Kind::Bullet, "").indented(1),
    ]);
    let split = Edit::SplitBlock {
        at: at(2, "", 0),
        new_block: id(7),
    };

    let planned =
        plan_edit(&split, whole_run(&before), caret(2, "", 0)).expect("the return is planned");

    assert_eq!(texts(&planned.patch.put), [(id(2), "")]);
    assert_eq!(planned.patch.put[0].block.kind(), BODY);
    assert_eq!(planned.patch.put[0].block.indent(), indent(1));
    assert_eq!(planned.patch.selection, caret(2, "", 0));
}

#[test]
fn join_puts_a_block_s_text_and_formats_at_the_end_of_the_one_before_and_the_caret_between() {
    let before = blocks(&[
        written((1, 1, 0x40), Kind::SmallHeading, "a0").with_spans(vec![span(0, 2, Formats::BOLD)]),
        written((1, 2, 0x80), BODY, "a1").with_spans(vec![span(0, 2, Formats::BOLD)]),
        written((1, 3, 0xc0), BODY, "a2"),
    ]);
    let join = Edit::JoinBlock { block: id(2) };

    let planned =
        plan_edit(&join, whole_run(&before), caret(2, "a1", 0)).expect("a join is planned");

    assert_eq!(texts(&planned.patch.put), [(id(1), "a0a1")]);
    let joined = &planned.patch.put[0].block;
    assert_eq!(joined.kind(), Kind::SmallHeading);
    assert_eq!(joined.spans(), [span(0, 4, Formats::BOLD)]);
    assert_eq!(planned.patch.remove, [id(2)]);
    assert_eq!(planned.patch.selection, caret(1, "a0a1", 2));
    assert_eq!(planned.inverse.put, before[..2]);
    assert_eq!(planned.inverse.remove, []);
}

#[test]
fn join_onto_an_empty_block_removes_the_empty_block_and_keeps_the_joined_one() {
    let before = blocks(&[
        written((1, 1, 0x40), BODY, "a0"),
        written((1, 2, 0x80), Kind::LargeHeading, ""),
        written((1, 3, 0xc0), Kind::Bullet, "a3"),
    ]);

    let planned = plan_edit(
        &Edit::JoinBlock { block: id(3) },
        whole_run(&before),
        caret(3, "a3", 0),
    )
    .expect("a join is planned");

    assert_eq!(planned.patch.put, []);
    assert_eq!(planned.patch.remove, [id(2)]);
    assert_eq!(planned.patch.selection, caret(3, "a3", 0));
}

#[test]
fn join_leaves_the_list_items_after_it_at_their_indents() {
    let before = blocks(&[
        written((1, 1, 0x20), BODY, "top"),
        written((1, 2, 0x40), Kind::Bullet, "one").indented(1),
        written((1, 3, 0x60), Kind::Bullet, "two").indented(2),
        written((1, 4, 0x80), Kind::Bullet, "three").indented(3),
        written((1, 5, 0xa0), BODY, "body").indented(4),
    ]);

    let planned = plan_edit(
        &Edit::JoinBlock { block: id(2) },
        whole_run(&before),
        caret(2, "one", 0),
    )
    .expect("a join is planned");

    let indents: Vec<_> = planned
        .patch
        .put
        .iter()
        .map(|put| (put.block.id(), put.block.indent()))
        .collect();
    assert_eq!(indents, [(id(1), indent(0))]);
    assert_eq!(planned.patch.remove, [id(2)]);
    assert_eq!(planned.inverse.put, before[..2]);
}

#[test]
fn join_is_refused_at_a_note_s_first_block_and_when_the_block_before_is_not_loaded() {
    let before = blocks(&[
        written((1, 1, 0x80), BODY, "a0"),
        written((2, 2, 0x80), BODY, "b0"),
        written((2, 3, 0xc0), BODY, "b1"),
    ]);
    let join = |block: u8, run: LoadedRun<'_>| {
        plan_edit(
            &Edit::JoinBlock { block: id(block) },
            run,
            caret(block, "", 0),
        )
        .map(|_| ())
    };
    let partly_loaded = LoadedRun {
        blocks: &before[2..],
        reaches_start: false,
        reaches_end: true,
    };

    assert_eq!(join(2, whole_run(&before)), Err(Refusal::FirstBlockOfNote));
    assert_eq!(join(1, whole_run(&before)), Err(Refusal::FirstBlockOfNote));
    assert_eq!(join(3, partly_loaded), Err(Refusal::NeighbourNotLoaded));
}

#[test]
fn split_is_refused_when_the_next_block_of_the_note_may_not_be_loaded() {
    let before = blocks(&[written((1, 1, 0x80), BODY, "ab")]);
    let run = LoadedRun {
        blocks: &before,
        reaches_start: true,
        reaches_end: false,
    };
    let split = Edit::SplitBlock {
        at: at(1, "ab", 1),
        new_block: id(7),
    };

    assert_eq!(
        plan_edit(&split, run, caret(1, "ab", 1)).map(|_| ()),
        Err(Refusal::NeighbourNotLoaded)
    );
}

#[test]
fn setting_a_list_item_s_kind_to_body_keeps_its_text_and_indent() {
    let before = blocks(&[
        written((1, 1, 0x40), BODY, "a"),
        written((1, 2, 0x80), Kind::Numbered, "b").indented(1),
    ]);
    let selection = TextSelection::caret(at(2, "b", 0));

    let planned = plan_edit(
        &Edit::SetKind {
            first: id(2),
            last: id(2),
            kind: BODY,
        },
        whole_run(&before),
        selection,
    )
    .expect("a change of kind is planned");

    let put = &planned.patch.put[0].block;
    assert_eq!(
        (put.kind(), put.indent(), put.text()),
        (BODY, indent(1), "b")
    );
    assert_eq!(planned.patch.selection, selection);
}

#[test]
fn typing_nothing_over_an_empty_range_changes_nothing_unless_it_moves_the_caret() {
    let before = blocks(&[written((1, 1, 0x80), BODY, "hello")]);
    let planned = |selection| {
        plan_edit(
            &typed(1, "hello", (2, 2), ""),
            whole_run(&before),
            selection,
        )
    };

    assert_eq!(
        planned(caret(1, "hello", 2)).map(|_| ()),
        Err(Refusal::ChangesNothing)
    );
    let moving = planned(caret(1, "hello", 4)).expect("an edit that moves the caret");
    assert_eq!(moving.patch.put, []);
    assert_eq!(moving.patch.selection, caret(1, "hello", 2));
}
