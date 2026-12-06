use host_ios::{FirstUse, ScrollViewActivity};
use host_shared::WarmUp;

fn warm_up_after_its_first_frame() -> WarmUp {
    let mut warm_up = WarmUp::new(&FirstUse {
        warm_up: true,
        keep_pipelines: false,
    });
    warm_up.frame_presented();
    warm_up
}

const SETTLED_AND_SEEN: ScrollViewActivity = ScrollViewActivity {
    host_wants_layout: false,
    host_wants_frame: false,
    frame_owed: false,
    frames_held_back: false,
    scroll_view_moving: false,
};

#[test]
fn the_ios_host_takes_a_warm_up_step_while_the_scroll_view_is_settled_and_its_scene_seen() {
    let warm_up = warm_up_after_its_first_frame();

    assert!(warm_up.steps_now(SETTLED_AND_SEEN.app_activity()));
}

#[test]
fn the_ios_host_takes_no_warm_up_step_while_frames_are_held_back_as_in_the_background() {
    let warm_up = warm_up_after_its_first_frame();

    assert!(
        !warm_up.steps_now(
            ScrollViewActivity {
                frames_held_back: true,
                ..SETTLED_AND_SEEN
            }
            .app_activity()
        )
    );
}

#[test]
fn the_ios_host_takes_no_warm_up_step_while_the_scroll_view_moves() {
    let warm_up = warm_up_after_its_first_frame();

    assert!(
        !warm_up.steps_now(
            ScrollViewActivity {
                scroll_view_moving: true,
                ..SETTLED_AND_SEEN
            }
            .app_activity()
        )
    );
}

#[test]
fn the_ios_host_takes_no_warm_up_step_while_a_frame_is_owed_or_wanted() {
    let warm_up = warm_up_after_its_first_frame();

    for activity in [
        ScrollViewActivity {
            frame_owed: true,
            ..SETTLED_AND_SEEN
        },
        ScrollViewActivity {
            host_wants_frame: true,
            ..SETTLED_AND_SEEN
        },
        ScrollViewActivity {
            host_wants_layout: true,
            ..SETTLED_AND_SEEN
        },
    ] {
        assert!(!warm_up.steps_now(activity.app_activity()), "{activity:?}");
    }
}
