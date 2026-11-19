use crate::support::{WINDOW, open_small_library, places, wheel};

#[test]
fn launch_loads_only_the_blocks_near_the_viewport() {
    let mut host = open_small_library(WINDOW);
    host.refresh();

    assert_eq!(
        places(host.app().loaded_blocks()),
        (22..=37).collect::<Vec<_>>()
    );
}

#[test]
fn scrolling_up_loads_the_blocks_above_and_lets_go_of_those_far_below() {
    let mut host = open_small_library(WINDOW);
    host.refresh();

    for _ in 0..20 {
        host.send_scroll(wheel(-3.0));
        host.refresh();
    }

    assert_eq!(host.app().viewport_offset(), Some(0));
    assert_eq!(
        places(host.app().loaded_blocks()),
        (0..=16).collect::<Vec<_>>()
    );
}
