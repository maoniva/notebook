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
    view.hold_note_view_margins(edited);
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

fn two_short_notes_grown() -> NotebookView {
    let mut view = two_short_notes();
    grown_by_a_block(
        &mut view,
        note(2),
        3,
        vec![
            laid_out(note(1), block(1), 26),
            laid_out(note(2), block(2), 26),
            laid_out(note(2), block(3), 26),
            laid_out(note(2), block(4), 26),
        ],
    );
    view
}

#[test]
fn a_short_note_that_grows_while_held_keeps_its_margins_so_nothing_above_its_new_block_moves() {
    let view = two_short_notes();
    assert_eq!(view.viewport_offset(), 301);
    assert_eq!(tops(view.laid_out_blocks()), [117, 408, 434]);

    let view = two_short_notes_grown();
    assert_eq!(view.viewport_offset(), 301);
    assert_eq!(tops(view.laid_out_blocks()), [117, 408, 434, 460]);
    assert_eq!(view.note_separators(), [300]);
    assert_eq!(view.notebook_height(), 627);
}

#[test]
fn held_margins_are_given_up_once_none_of_the_notes_blocks_or_separators_is_on_screen() {
    let mut view = two_short_notes_grown();
    view.scroll_by(-190);
    assert_eq!(view.viewport_offset(), 111);
    assert_eq!(tops(view.laid_out_blocks()), [117, 408, 434, 460]);

    view.scroll_by(-13);
    assert_eq!(view.viewport_offset(), 98);
    assert_eq!(tops(view.laid_out_blocks()), [117, 408, 434, 460]);

    view.scroll_by(-1);
    assert_eq!(view.viewport_offset(), 97);
    assert_eq!(tops(view.laid_out_blocks()), [117, 397, 423, 449]);
    assert_eq!(view.notebook_height(), 601);
}

#[test]
fn once_the_reader_has_scrolled_on_to_the_next_note_the_release_moves_nothing_in_view() {
    let blocks = |grown: bool| {
        let mut blocks = vec![
            laid_out(note(1), block(1), 26),
            laid_out(note(2), block(2), 26),
        ];
        if grown {
            blocks.push(laid_out(note(2), block(3), 26));
        }
        blocks.push(laid_out(note(3), block(4), 26));
        blocks
    };
    let mut view = opened(
        vec![
            entry(note(1), 1, 26),
            entry(note(2), 1, 26),
            entry(note(3), 1, 26),
        ],
        blocks(false),
    );
    view.scroll_to(301);
    assert_eq!(tops(view.laid_out_blocks()), [117, 418, 719]);
    grown_by_a_block(&mut view, note(2), 2, blocks(true));
    assert_eq!(tops(view.laid_out_blocks()), [117, 418, 444, 745]);

    view.scroll_by(326);
    assert_eq!(view.viewport_offset(), 627 - 26);
    assert_eq!(tops(view.laid_out_blocks()), [117, 408, 434, 719]);
    assert_eq!(view.scrolled_distance(), 301 + 326);
}

#[test]
fn the_first_note_at_the_notebooks_top_keeps_its_margins_until_a_scroll_leaves_paper_above_it_in_their_place()
 {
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
    assert_eq!(tops(view.laid_out_blocks()), [117, 143, 444]);

    view.scroll_by(1);
    assert_eq!(view.viewport_offset(), 0);
    assert_eq!(view.paper_above_first_note(), 9);
    assert_eq!(tops(view.laid_out_blocks()), [116, 142, 427]);
}

#[test]
fn going_on_to_write_elsewhere_keeps_held_margins_whose_giving_up_would_move_what_is_on_screen() {
    let mut view = two_short_notes_grown();
    view.give_up_margins_that_move_nothing();
    assert_eq!(view.viewport_offset(), 301);
    assert_eq!(tops(view.laid_out_blocks()), [117, 408, 434, 460]);
}

#[test]
fn going_on_to_write_elsewhere_gives_up_held_margins_off_screen() {
    let mut view = two_short_notes_grown();
    view.set_viewport_anchor(notebook_view::ViewportAnchor {
        block: block(1),
        distance_below_viewport_top: 117,
    });
    assert_eq!(tops(view.laid_out_blocks()), [117, 397, 423, 449]);
}

#[test]
fn a_new_viewport_height_gives_up_every_held_margin() {
    let mut view = two_short_notes_grown();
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
    view.hold_note_view_margins(note(1));
    view.change_note(note(1), 5, 100);
    view.set_laid_out_run(whole_run(blocks(5)));
    assert_eq!(tops(view.laid_out_blocks()), [40, 140, 240, 340, 440]);
    assert_eq!(view.notebook_height(), 580);
}

#[test]
fn a_removed_note_gives_up_its_held_margins_so_a_note_put_back_gets_margins_for_its_new_height() {
    let mut view = two_short_notes();
    view.hold_note_view_margins(note(2));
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
    view.insert_note(1, note(2));
    view.hold_note_view_margins(note(2));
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
