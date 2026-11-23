use notebook_view::{LaidOutRun, NotebookView, ViewportAnchor};

use crate::block_tops::{NOTE_VIEW_MARGINS, block, entry, laid_out, note};

fn note_2_of_three_long_notes() -> LaidOutRun {
    LaidOutRun {
        blocks: (21..=30)
            .map(|number| laid_out(note(2), block(number), 100))
            .collect(),
        reaches_start: false,
        reaches_end: false,
    }
}

fn three_long_notes_read_in_the_middle() -> NotebookView {
    let mut view = NotebookView::new(
        vec![
            entry(note(1), 10, 1000),
            entry(note(2), 10, 1000),
            entry(note(3), 10, 1000),
        ],
        NOTE_VIEW_MARGINS,
        300,
    );
    view.set_laid_out_run(note_2_of_three_long_notes());
    view.set_viewport_anchor(ViewportAnchor {
        block: block(25),
        distance_below_viewport_top: 50,
    });
    view
}

#[test]
fn notes_put_in_another_order_keep_the_kept_block_where_it_was_on_screen() {
    let mut view = three_long_notes_read_in_the_middle();
    assert_eq!(view.viewport_offset(), 1471);
    let kept = view.viewport_anchor_on(block(25)).expect("laid out");

    view.reorder_notes(
        &[note(1), note(3), note(2)],
        LaidOutRun {
            reaches_end: true,
            ..note_2_of_three_long_notes()
        },
        Some(kept),
    );

    let order: Vec<_> = view.notes().iter().map(|entry| entry.id).collect();
    assert_eq!(order, [note(1), note(3), note(2)]);
    assert_eq!(view.viewport_offset(), 2552);
    assert_eq!(
        view.viewport_anchor_on(block(25)),
        Some(ViewportAnchor {
            block: block(25),
            distance_below_viewport_top: 50,
        })
    );
    assert_eq!(view.notebook_height(), 3242);
}

#[test]
fn notes_put_in_another_order_keep_a_kept_block_lower_on_screen_than_the_viewport_anchor() {
    let mut view = three_long_notes_read_in_the_middle();
    let kept = view.viewport_anchor_on(block(27)).expect("laid out");
    assert_eq!(kept.distance_below_viewport_top, 250);

    view.reorder_notes(
        &[note(2), note(1), note(3)],
        note_2_of_three_long_notes(),
        Some(kept),
    );

    assert_eq!(view.viewport_anchor_on(block(27)), Some(kept));
    assert_eq!(view.viewport_offset(), 390);
}
