use crate::support::{WINDOW, glyph_run_tops, open_small_library, places, wheel};

#[test]
fn launch_loads_only_the_blocks_near_the_viewport() {
    let (mut host, _library_folder) = open_small_library(WINDOW);
    host.refresh();

    assert_eq!(
        places(host.app().loaded_blocks()),
        (24..=35).collect::<Vec<_>>()
    );
}

#[test]
fn scrolling_up_loads_the_blocks_above_and_lets_go_of_those_far_below() {
    let (mut host, _library_folder) = open_small_library(WINDOW);
    host.refresh();

    for _ in 0..40 {
        host.send_scroll(wheel(-3.0));
        host.refresh();
    }

    assert_eq!(
        glyph_run_tops(host.force_frame()),
        [212.0, 300.0, 386.0, 446.0],
        "the blocks that show, and those up to a viewport's height below"
    );
    host.send_scroll(wheel(-1.0));
    assert_eq!(host.refresh(), None);
    assert_eq!(
        places(host.app().loaded_blocks()),
        (0..=3).collect::<Vec<_>>()
    );
}
