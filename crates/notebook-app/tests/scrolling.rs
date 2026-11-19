use host_contract::EventOutcome;

use crate::support::{
    WINDOW, glyph_run_tops, open_small_library, places, text_in_small_library, wheel,
};

#[test]
fn a_wheel_moves_the_viewport_offset_by_three_lines_a_click() {
    let mut host = open_small_library(WINDOW);
    host.refresh();
    assert_eq!(host.app().viewport_offset(), Some(4203));

    let outcome = host.send_scroll(wheel(-2.0));
    host.refresh().expect("scrolling asks for a frame");

    assert_eq!(outcome, EventOutcome::Handled);
    assert_eq!(host.app().viewport_offset(), Some(4047));
}

#[test]
fn scrolling_up_draws_the_blocks_above() {
    let mut host = open_small_library(WINDOW);
    host.refresh();

    host.send_scroll(wheel(-6.0));
    host.refresh();

    let drawn: Vec<_> = host
        .app()
        .drawn_blocks()
        .iter()
        .map(|placed| placed.block)
        .collect();
    assert_eq!(host.app().viewport_offset(), Some(3735));
    assert_eq!(places(drawn.iter().copied()), [29, 30, 31, 32]);
    assert!(text_in_small_library(drawn[0]).starts_with("Kept late quiet read vu kept fiancée"));
}

#[test]
fn blocks_are_drawn_at_their_block_tops_in_whole_pixels() {
    let mut host = open_small_library(WINDOW);
    host.refresh();
    host.send_scroll(wheel(-1.5));

    let frame = host.refresh().expect("scrolling asks for a frame").clone();

    let offset = host.app().viewport_offset().expect("the notebook is open");
    let block_tops: Vec<u64> = host
        .app()
        .drawn_blocks()
        .iter()
        .map(|placed| placed.block_top)
        .collect();
    assert_eq!(offset, 4086);
    assert_eq!(block_tops, [4061, 4147, 4207, 4319, 4379, 4413]);
    let screen_tops: Vec<f32> = block_tops
        .iter()
        .map(|top| {
            let below_viewport_top = i64::try_from(*top).unwrap() - i64::try_from(offset).unwrap();
            f32::from(i16::try_from(below_viewport_top).unwrap())
        })
        .collect();
    assert_eq!(glyph_run_tops(&frame), screen_tops);
}

#[test]
fn scrolling_past_the_end_leaves_the_viewport_at_the_end() {
    let mut host = open_small_library(WINDOW);
    host.refresh();
    let offset_at_launch = host.app().viewport_offset();

    host.send_scroll(wheel(5.0));

    assert_eq!(host.app().viewport_offset(), offset_at_launch);
    assert_eq!(host.refresh(), None);
}
