use crate::stored_image::assert_matches_stored_image;
use crate::support::{WINDOW, open_small_library, places};

#[test]
fn the_small_library_opens_at_its_newest_block_and_draws_the_stored_frame() {
    let mut host = open_small_library(WINDOW);

    let frame = host.refresh().expect("the app asks for its first frame");

    assert_matches_stored_image(host_test::draw_image(frame), "small-library-first-frame");
}

#[test]
fn the_first_frame_ends_with_the_newest_block_of_the_notebook() {
    let mut host = open_small_library(WINDOW);
    host.refresh();

    let drawn = host.app().drawn_blocks().iter().map(|placed| placed.block);

    assert_eq!(places(drawn).last(), Some(&37));
}
