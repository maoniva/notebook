use host_contract::EventOutcome;

use crate::stored_image::assert_matches_stored_image;
use crate::support::{WINDOW, glyph_run_tops, open_small_library, wheel};

#[test]
fn a_wheel_moves_the_viewport_offset_by_three_lines_a_click() {
    let mut host = open_small_library(WINDOW);
    let first_frame = host.refresh().expect("the app asks for its first frame");
    assert_eq!(
        glyph_run_tops(first_frame),
        [-56.0, 4.0, 116.0, 176.0, 210.0]
    );

    let outcome = host.send_scroll(wheel(-2.0));
    let frame = host.refresh().expect("scrolling asks for a frame");

    assert_eq!(outcome, EventOutcome::Handled);
    assert_eq!(
        glyph_run_tops(frame),
        [-72.0, 14.0, 100.0, 160.0, 272.0, 332.0]
    );
}

#[test]
fn scrolling_up_draws_the_blocks_above() {
    let mut host = open_small_library(WINDOW);
    host.refresh();

    host.send_scroll(wheel(-6.0));
    let frame = host.refresh().expect("scrolling asks for a frame");

    assert_eq!(glyph_run_tops(frame), [-139.0, 51.0, 240.0, 326.0]);
    assert_matches_stored_image(host_test::draw_image(frame), "small-library-six-clicks-up");
}

#[test]
fn blocks_are_drawn_at_their_block_tops_in_whole_pixels() {
    let mut host = open_small_library(WINDOW);
    host.refresh();
    host.send_scroll(wheel(-1.5));

    let frame = host.refresh().expect("scrolling asks for a frame");

    assert_eq!(
        glyph_run_tops(frame),
        [-25.0, 61.0, 121.0, 233.0, 293.0, 327.0]
    );
}

#[test]
fn scrolling_past_the_end_leaves_the_viewport_at_the_end() {
    let mut host = open_small_library(WINDOW);
    host.refresh();

    let outcome = host.send_scroll(wheel(5.0));

    assert_eq!(outcome, EventOutcome::Handled);
    assert_eq!(host.refresh(), None);
    assert_eq!(
        glyph_run_tops(host.force_frame()),
        [-56.0, 4.0, 116.0, 176.0, 210.0]
    );
}
