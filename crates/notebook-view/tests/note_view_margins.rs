use notebook_model::NoteId;
use notebook_view::{LaidOutBlock, LaidOutRun, NoteEntry, NotebookView};

use crate::block_tops::{NOTE_VIEW_MARGINS, block, entry, laid_out, note, tops};

const fn whole_run(blocks: Vec<LaidOutBlock>) -> LaidOutRun {
    LaidOutRun {
        blocks,
        reaches_start: true,
        reaches_end: true,
    }
}

fn opened(notes: Vec<NoteEntry>, blocks: Vec<LaidOutBlock>) -> NotebookView {
    let mut view = NotebookView::new(notes, NOTE_VIEW_MARGINS, 300);
    view.set_laid_out_run(whole_run(blocks));
    view
}

fn grown_by_a_block(
    view: &mut NotebookView,
    edited: NoteId,
    block_count: u64,
    blocks: Vec<LaidOutBlock>,
) {
    view.change_note(edited, block_count, 26);
    view.set_laid_out_run(whole_run(blocks));
}

fn two_short_notes() -> NotebookView {
    let mut view = opened(
        vec![entry(note(1), 1, 26), entry(note(2), 2, 52)],
        vec![
            laid_out(note(1), block(1), 26),
            laid_out(note(2), block(2), 26),
            laid_out(note(2), block(3), 26),
        ],
    );
    view.scroll_to_end();
    view
}

fn second_note_grown(view: &mut NotebookView) {
    grown_by_a_block(
        view,
        note(2),
        3,
        vec![
            laid_out(note(1), block(1), 26),
            laid_out(note(2), block(2), 26),
            laid_out(note(2), block(3), 26),
            laid_out(note(2), block(4), 26),
        ],
    );
}

fn two_short_notes_grown_while_held() -> NotebookView {
    let mut view = two_short_notes();
    view.hold_margins();
    second_note_grown(&mut view);
    view
}

#[test]
fn a_short_note_that_grows_moves_its_text_up_by_40_parts_in_100_of_the_added_height() {
    let mut view = two_short_notes();
    assert_eq!(view.viewport_offset(), 301);
    assert_eq!(tops(view.laid_out_blocks()), [117, 408, 434]);

    second_note_grown(&mut view);
    assert_eq!(view.viewport_offset(), 301);
    assert_eq!(tops(view.laid_out_blocks()), [117, 397, 423, 449]);
    assert_eq!(view.note_separators(), [300]);
    assert_eq!(view.notebook_height(), 601);
}

#[test]
fn a_short_note_moves_its_text_up_when_the_viewport_anchor_is_in_another_note() {
    let mut view = two_short_notes();
    view.scroll_by(-190);
    assert_eq!(view.viewport_offset(), 111);

    second_note_grown(&mut view);
    assert_eq!(view.viewport_offset(), 111);
    assert_eq!(tops(view.laid_out_blocks()), [117, 397, 423, 449]);
}

#[test]
fn the_first_note_at_the_notebooks_top_moves_its_text_up_and_leaves_no_paper_above_it() {
    let mut view = opened(
        vec![entry(note(1), 1, 26), entry(note(2), 1, 26)],
        vec![
            laid_out(note(1), block(1), 26),
            laid_out(note(2), block(2), 26),
        ],
    );
    assert_eq!(tops(view.laid_out_blocks()), [117, 418]);
    grown_by_a_block(
        &mut view,
        note(1),
        2,
        vec![
            laid_out(note(1), block(1), 26),
            laid_out(note(1), block(3), 26),
            laid_out(note(2), block(2), 26),
        ],
    );
    assert_eq!(view.viewport_offset(), 0);
    assert_eq!(view.paper_above_first_note(), 0);
    assert_eq!(tops(view.laid_out_blocks()), [107, 133, 418]);
}

#[test]
fn a_short_note_that_grows_while_margins_are_held_keeps_its_margins_so_nothing_above_its_new_block_moves()
 {
    let view = two_short_notes_grown_while_held();
    assert_eq!(view.viewport_offset(), 301);
    assert_eq!(tops(view.laid_out_blocks()), [117, 408, 434, 460]);
    assert_eq!(view.note_separators(), [300]);
    assert_eq!(view.notebook_height(), 627);
}

#[test]
fn held_margins_stay_held_while_the_viewport_moves() {
    let mut view = two_short_notes_grown_while_held();
    view.scroll_by(-204);
    assert_eq!(view.viewport_offset(), 97);
    assert_eq!(tops(view.laid_out_blocks()), [117, 408, 434, 460]);
}

#[test]
fn margins_no_longer_held_follow_the_notes_size_and_keep_its_note_view_where_it_was_on_screen() {
    let mut view = two_short_notes_grown_while_held();
    view.keep_share_of_held_margins(0);
    assert_eq!(view.viewport_offset(), 301);
    assert_eq!(tops(view.laid_out_blocks()), [117, 397, 423, 449]);
    assert_eq!(view.notebook_height(), 601);
}

#[test]
fn a_new_viewport_height_gives_up_every_held_margin() {
    let mut view = two_short_notes_grown_while_held();
    view.set_viewport_height(400);
    assert_eq!(tops(view.laid_out_blocks()), [157, 537, 563, 589]);
}

#[test]
fn a_short_notes_margins_and_height_fill_the_viewport_exactly_for_an_odd_remainder() {
    let view = opened(
        vec![entry(note(1), 1, 27), entry(note(2), 1, 26)],
        vec![
            laid_out(note(1), block(1), 27),
            laid_out(note(2), block(2), 26),
        ],
    );
    assert_eq!(tops(view.laid_out_blocks()), [117, 418]);
    assert_eq!(view.note_separators(), [300]);
}

#[test]
fn a_held_note_taller_than_the_viewport_keeps_the_margins_a_long_note_always_has() {
    let blocks = |count: u8| {
        (1..=count)
            .map(|number| laid_out(note(1), block(number), 100))
            .collect::<Vec<_>>()
    };
    let mut view = opened(vec![entry(note(1), 4, 400)], blocks(4));
    view.scroll_to(200);
    view.hold_margins();
    view.change_note(note(1), 5, 100);
    view.set_laid_out_run(whole_run(blocks(5)));
    assert_eq!(tops(view.laid_out_blocks()), [40, 140, 240, 340, 440]);
    assert_eq!(view.notebook_height(), 580);
}

#[test]
fn a_removed_note_gives_up_its_held_margins_so_a_note_put_back_gets_margins_for_its_new_height() {
    let mut view = two_short_notes_grown_while_held();
    view.remove_note(note(2));
    view.set_laid_out_run(whole_run(vec![laid_out(note(1), block(1), 26)]));
    assert_eq!(view.notebook_height(), 300);

    view.insert_note(1, note(2));
    view.change_note(note(2), 3, 78);
    view.set_laid_out_run(whole_run(vec![
        laid_out(note(1), block(1), 26),
        laid_out(note(2), block(2), 26),
        laid_out(note(2), block(3), 26),
        laid_out(note(2), block(4), 26),
    ]));
    assert_eq!(tops(view.laid_out_blocks()), [117, 397, 423, 449]);
    assert_eq!(view.notebook_height(), 601);
}

#[test]
fn a_note_put_back_holds_no_margins_before_it_holds_its_blocks() {
    let mut view = opened(
        vec![entry(note(1), 1, 26)],
        vec![laid_out(note(1), block(1), 26)],
    );
    view.hold_margins();
    view.insert_note(1, note(2));
    view.change_note(note(2), 3, 78);
    view.set_laid_out_run(whole_run(vec![
        laid_out(note(1), block(1), 26),
        laid_out(note(2), block(2), 26),
        laid_out(note(2), block(3), 26),
        laid_out(note(2), block(4), 26),
    ]));
    assert_eq!(tops(view.laid_out_blocks()), [117, 397, 423, 449]);
    assert_eq!(view.notebook_height(), 601);
}

#[test]
fn a_share_of_held_margins_lies_between_those_held_and_those_that_follow_the_notes_size() {
    let mut view = two_short_notes_grown_while_held();
    view.keep_share_of_held_margins(5_000);
    assert_eq!(tops(view.laid_out_blocks()), [117, 403, 429, 455]);
    assert_eq!(view.notebook_height(), 615);
    assert!(view.has_held_margins());

    view.keep_share_of_held_margins(0);
    assert_eq!(tops(view.laid_out_blocks()), [117, 397, 423, 449]);
    assert_eq!(view.notebook_height(), 601);
    assert!(!view.has_held_margins());
}

#[test]
fn margins_held_again_partway_through_giving_them_up_stay_as_they_are() {
    let mut view = two_short_notes_grown_while_held();
    view.keep_share_of_held_margins(5_000);
    view.hold_margins();
    assert_eq!(tops(view.laid_out_blocks()), [117, 403, 429, 455]);
    assert_eq!(view.notebook_height(), 615);
}
