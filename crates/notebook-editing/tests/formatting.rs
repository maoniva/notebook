use notebook_editing::{Edit, Refusal, plan_edit};
use notebook_model::{Formats, Selection, TextPosition};

use crate::support::{BODY, at, blocks, id, note, span, whole_run, written};

const BOLD: Formats = Formats::BOLD;
const ITALIC: Formats = Formats::ITALIC;
const UNDERLINE: Formats = Formats::UNDERLINE;

const fn formatted(start: TextPosition, end: TextPosition, format: Formats, on: bool) -> Edit {
    Edit::SetFormat {
        start,
        end,
        format,
        on,
    }
}

const TWELVE: &str = "abcdefghijkl";

fn spans_after(
    spans: Vec<notebook_model::Span>,
    (start, end): (usize, usize),
    format: Formats,
    on: bool,
) -> Vec<notebook_model::Span> {
    let before = blocks(&[written((1, 1, 0x40), BODY, TWELVE).with_spans(spans)]);
    let selection = Selection {
        anchor: at(1, TWELVE, start),
        head: at(1, TWELVE, end),
    };
    let planned = plan_edit(
        &formatted(selection.anchor, selection.head, format, on),
        whole_run(&before),
        selection,
    )
    .expect("a format over one block is planned");
    assert_eq!(planned.patch.selection, selection);
    assert_eq!(planned.inverse.selection, selection);
    planned.patch.put[0].block.spans().to_vec()
}

#[test]
fn a_format_set_over_a_range_joins_the_touching_span_of_the_same_formats() {
    assert_eq!(
        spans_after(vec![span(4, 8, BOLD)], (8, 10), BOLD, true),
        [span(4, 10, BOLD)]
    );
}

#[test]
fn a_format_set_over_part_of_a_span_splits_it_where_the_formats_differ() {
    assert_eq!(
        spans_after(vec![span(4, 8, BOLD)], (2, 6), ITALIC, true),
        [
            span(2, 4, ITALIC),
            span(4, 6, BOLD.with(ITALIC)),
            span(6, 8, BOLD)
        ]
    );
}

#[test]
fn a_format_cleared_inside_a_span_keeps_the_rest_of_it() {
    assert_eq!(
        spans_after(vec![span(4, 8, BOLD)], (5, 7), BOLD, false),
        [span(4, 5, BOLD), span(7, 8, BOLD)]
    );
    assert_eq!(
        spans_after(vec![span(0, 4, BOLD.with(ITALIC))], (0, 4), ITALIC, false),
        [span(0, 4, BOLD)]
    );
}

#[test]
fn a_format_cleared_after_it_was_set_gives_back_the_spans_before() {
    let underlined = spans_after(vec![span(4, 8, BOLD)], (0, 12), UNDERLINE, true);
    assert_eq!(
        underlined,
        [
            span(0, 4, UNDERLINE),
            span(4, 8, BOLD.with(UNDERLINE)),
            span(8, 12, UNDERLINE)
        ]
    );
    assert_eq!(
        spans_after(underlined, (0, 12), UNDERLINE, false),
        [span(4, 8, BOLD)]
    );
}

#[test]
fn a_format_set_backwards_over_a_selection_formats_the_same_text() {
    assert_eq!(
        spans_after(Vec::new(), (6, 2), BOLD, true),
        [span(2, 6, BOLD)]
    );
}

#[test]
fn a_format_across_blocks_and_notes_changes_each_block_the_range_touches_and_is_undone_whole() {
    let before = blocks(&[
        written((1, 1, 0x40), BODY, "ab"),
        written((1, 2, 0x80), BODY, ""),
        written((1, 3, 0xc0), BODY, "cd"),
        written((2, 4, 0x40), BODY, "ef").with_spans(vec![span(0, 2, BOLD)]),
        written((2, 5, 0x80), BODY, "gh"),
    ]);
    let selection = Selection {
        anchor: at(1, "ab", 1),
        head: at(5, "gh", 1),
    };

    let planned = plan_edit(
        &formatted(selection.anchor, selection.head, BOLD, true),
        whole_run(&before),
        selection,
    )
    .expect("a format across notes is planned");

    let put: Vec<_> = planned
        .patch
        .put
        .iter()
        .map(|put| (put.note, put.block.id(), put.block.spans().to_vec()))
        .collect();
    assert_eq!(
        put,
        [
            (note(1), id(1), vec![span(1, 2, BOLD)]),
            (note(1), id(3), vec![span(0, 2, BOLD)]),
            (note(2), id(5), vec![span(0, 1, BOLD)]),
        ]
    );
    assert_eq!(planned.patch.remove, []);
    assert_eq!(planned.patch.selection, selection);
    assert_eq!(
        planned.inverse.put,
        [before[0].clone(), before[2].clone(), before[4].clone()]
    );
    assert_eq!(planned.inverse.remove, []);
    assert_eq!(planned.inverse.selection, selection);
}

#[test]
fn a_format_the_range_already_has_or_at_a_caret_changes_nothing() {
    let before = blocks(&[written((1, 1, 0x40), BODY, TWELVE).with_spans(vec![span(2, 6, BOLD)])]);
    let planned = |start: usize, end: usize| {
        let selection = Selection {
            anchor: at(1, TWELVE, start),
            head: at(1, TWELVE, end),
        };
        plan_edit(
            &formatted(selection.anchor, selection.head, BOLD, true),
            whole_run(&before),
            selection,
        )
        .map(|_| ())
    };

    assert_eq!(
        [planned(2, 6), planned(9, 9)],
        [Err(Refusal::ChangesNothing), Err(Refusal::ChangesNothing)]
    );
}
