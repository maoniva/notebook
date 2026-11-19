use geometry::Size;
use host_test::linux_desktop_state;

use crate::support::{WINDOW, open_small_library, places, wheel};

#[test]
fn a_wider_window_lays_the_blocks_out_again_and_keeps_the_block_at_the_viewport_top_in_place() {
    let mut host = open_small_library(WINDOW);
    host.refresh();
    host.send_scroll(wheel(-4.0));
    host.refresh();
    let top_block_before = host.app().drawn_blocks()[0];
    let heights_before: Vec<u32> = host
        .app()
        .drawn_blocks()
        .iter()
        .map(|placed| placed.height)
        .collect();
    let offset_before = host.app().viewport_offset().unwrap();

    host.set_state(linux_desktop_state(Size::new(720.0, 360.0)));
    let frame = host.refresh().expect("a new size asks for a frame");

    assert_eq!(frame.size, Size::new(720.0, 360.0));
    let top_block_after = host.app().drawn_blocks()[0];
    let offset_after = host.app().viewport_offset().unwrap();
    assert_eq!(top_block_after.block, top_block_before.block);
    assert_eq!(
        top_block_after.block_top.wrapping_sub(offset_after),
        top_block_before.block_top.wrapping_sub(offset_before)
    );
    assert_eq!(places([top_block_after.block]), [31]);
    let heights_after: Vec<u32> = host
        .app()
        .drawn_blocks()
        .iter()
        .map(|placed| placed.height)
        .collect();
    assert_eq!(
        (heights_before, heights_after),
        (vec![86, 86, 60, 112], vec![86, 60, 34, 86, 60])
    );
}
