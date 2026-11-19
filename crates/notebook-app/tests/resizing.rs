use geometry::Size;
use host_test::linux_desktop_state;

use crate::support::{WINDOW, glyph_run_tops, open_small_library, wheel};

#[test]
fn a_wider_window_lays_the_blocks_out_again_and_keeps_the_block_at_the_viewport_top_in_place() {
    let mut host = open_small_library(WINDOW);
    host.refresh();
    host.send_scroll(wheel(-4.0));
    let narrow_frame = host.refresh().expect("scrolling asks for a frame");
    assert_eq!(glyph_run_tops(narrow_frame), [84.0, 170.0, 256.0, 316.0]);

    host.set_state(linux_desktop_state(Size::new(720.0, 360.0)));
    let frame = host.refresh().expect("a new size asks for a frame");

    assert_eq!(frame.size, Size::new(720.0, 360.0));
    assert_eq!(glyph_run_tops(frame), [84.0, 170.0, 230.0, 264.0, 350.0]);
}
