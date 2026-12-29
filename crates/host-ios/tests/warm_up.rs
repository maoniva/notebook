use host_contract::ScrollerMotion;
use host_ios::{FirstUse, PlatformMenuOrAlertPresence, ScrollViewActivity, ScrollViewMotion};
use host_shared::WarmUp;

const fn warm_up_after_its_first_frame() -> WarmUp {
    let mut warm_up = WarmUp::new(&FirstUse {
        warm_up: true,
        keep_pipelines: false,
    });
    warm_up.frame_presented();
    warm_up
}

const SETTLED: ScrollViewMotion = ScrollViewMotion {
    scroll_view: ScrollerMotion::Settled,
    child_held_or_moving: false,
    toolbar_holds_finger: false,
};

const SETTLED_AND_SEEN: ScrollViewActivity = ScrollViewActivity {
    frame_or_layout_wanted: false,
    frame_owed: false,
    frames_held_back: false,
    platform_menu_or_alert: PlatformMenuOrAlertPresence::None,
    motion: SETTLED,
};

const fn steps_while(motion: ScrollViewMotion) -> bool {
    warm_up_after_its_first_frame().steps_now(
        ScrollViewActivity {
            motion,
            ..SETTLED_AND_SEEN
        }
        .app_activity(),
    )
}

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
fn the_ios_host_takes_no_warm_up_step_while_the_scroll_view_is_dragged_or_decelerates() {
    for scroll_view in [ScrollerMotion::Dragging, ScrollerMotion::Decelerating] {
        assert!(
            !steps_while(ScrollViewMotion {
                scroll_view,
                ..SETTLED
            }),
            "{scroll_view:?}"
        );
    }
}

#[test]
fn the_ios_host_takes_no_warm_up_step_while_a_child_scroll_view_is_held_or_moving() {
    assert!(!steps_while(ScrollViewMotion {
        child_held_or_moving: true,
        ..SETTLED
    }));
}

#[test]
fn the_ios_host_takes_no_warm_up_step_while_the_toolbar_holds_a_finger() {
    assert!(!steps_while(ScrollViewMotion {
        toolbar_holds_finger: true,
        ..SETTLED
    }));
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
            frame_or_layout_wanted: true,
            ..SETTLED_AND_SEEN
        },
    ] {
        assert!(!warm_up.steps_now(activity.app_activity()), "{activity:?}");
    }
}

#[test]
fn the_ios_host_takes_no_warm_up_step_while_a_menu_or_an_alert_of_the_platform_s_waits_or_is_open()
{
    let warm_up = warm_up_after_its_first_frame();

    assert!(
        !warm_up.steps_now(
            ScrollViewActivity {
                platform_menu_or_alert: PlatformMenuOrAlertPresence::WaitingOrOpen,
                ..SETTLED_AND_SEEN
            }
            .app_activity()
        )
    );
}
