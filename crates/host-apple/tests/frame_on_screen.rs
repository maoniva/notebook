use drawing::DisplayList;
use geometry::{Scale, Size};
use host_apple::{AfterFailedFrames, FailedFrames, FrameOnScreen, HandedOver};
use host_contract::Frame;

const fn frame() -> Frame {
    Frame {
        size: Size::new(100.0, 50.0),
        scale: Scale(2.0),
        display_list: DisplayList::new(),
    }
}

#[test]
fn an_idle_app_whose_frames_the_graphics_card_refuses_and_fails_is_drawn_again_twice_and_then_no_more()
 {
    let mut failed_frames = FailedFrames::default();
    let mut on_screen = FrameOnScreen::default();
    on_screen.drawn(frame(), Ok(()));
    let made = failed_frames.commands_made();
    let mut host_woken = failed_frames.commands_ended(Some(made), true);
    let mut draws = 0;

    while host_woken && draws < 10 {
        host_woken = false;
        if let Some(after) = failed_frames.take_answer() {
            on_screen.frames_failed(after);
        }
        if on_screen.is_owed() {
            draws += 1;
            failed_frames.start_frame();
            let made = failed_frames.commands_made();
            host_woken = failed_frames.commands_ended(Some(made), true);
            failed_frames.end_frame(false);
            on_screen.drawn(frame(), Err(HandedOver::Commands));
        }
    }

    assert_eq!(draws, 2);
    assert!(!on_screen.is_owed());
}

#[test]
fn a_failed_frame_is_drawn_again_though_it_equals_the_one_presented() {
    let mut on_screen = FrameOnScreen::default();
    on_screen.drawn(frame(), Ok(()));
    assert!(on_screen.shows_already(&frame()));

    on_screen.frames_failed(AfterFailedFrames::DrawAgain);

    assert!(on_screen.is_owed());
    assert!(!on_screen.shows_already(&frame()));
}

#[test]
fn after_several_failed_frames_none_is_owed_but_an_equal_one_the_app_wants_is_drawn() {
    let mut on_screen = FrameOnScreen::default();
    on_screen.drawn(frame(), Ok(()));

    on_screen.frames_failed(AfterFailedFrames::WaitForTheApp);

    assert!(!on_screen.is_owed());
    assert!(!on_screen.shows_already(&frame()));
}

#[test]
fn a_redraw_not_made_yet_is_no_longer_owed_after_several_failed_frames() {
    let mut on_screen = FrameOnScreen::default();
    on_screen.frames_failed(AfterFailedFrames::DrawAgain);

    on_screen.frames_failed(AfterFailedFrames::WaitForTheApp);

    assert!(!on_screen.is_owed());
}

#[test]
fn a_frame_a_hidden_window_gave_no_drawable_for_stays_owed_after_several_failed_frames() {
    let mut on_screen = FrameOnScreen::default();
    on_screen.drawn(frame(), Err(HandedOver::Nothing));

    on_screen.frames_failed(AfterFailedFrames::WaitForTheApp);

    assert!(on_screen.is_owed());
}

#[test]
fn a_frame_owed_for_a_scene_that_could_not_be_seen_stays_owed_whatever_failed_before_it_is_drawn() {
    let mut on_screen = FrameOnScreen::default();
    on_screen.owe();

    on_screen.frames_failed(AfterFailedFrames::DrawAgain);
    on_screen.frames_failed(AfterFailedFrames::WaitForTheApp);

    assert!(on_screen.is_owed());
}

#[test]
fn a_frame_presented_or_shown_already_settles_the_one_owed() {
    let mut on_screen = FrameOnScreen::default();
    on_screen.owe();
    on_screen.drawn(frame(), Ok(()));
    assert!(!on_screen.is_owed());

    on_screen.owe();
    assert!(on_screen.shows_already(&frame()));
    assert!(!on_screen.is_owed());
}

#[test]
fn a_frame_owed_whatever_failed_is_owed_only_until_several_fail_once_it_was_drawn_and_refused() {
    let mut on_screen = FrameOnScreen::default();
    on_screen.owe();

    on_screen.drawn(frame(), Err(HandedOver::Commands));
    assert!(on_screen.is_owed());
    on_screen.frames_failed(AfterFailedFrames::WaitForTheApp);

    assert!(!on_screen.is_owed());
}

#[test]
fn a_held_frame_is_owed_and_one_owed_until_several_fail_stays_so_while_held() {
    let mut held = FrameOnScreen::default();
    held.owe_held_frame();
    assert!(held.is_owed());

    let mut held_after_a_failure = FrameOnScreen::default();
    held_after_a_failure.frames_failed(AfterFailedFrames::DrawAgain);
    held_after_a_failure.owe_held_frame();
    held_after_a_failure.frames_failed(AfterFailedFrames::WaitForTheApp);
    assert!(!held_after_a_failure.is_owed());
}

#[test]
fn a_frame_owed_afresh_is_drawn_though_it_equals_the_one_presented() {
    let mut on_screen = FrameOnScreen::default();
    on_screen.drawn(frame(), Ok(()));

    on_screen.owe_afresh();

    assert!(!on_screen.shows_already(&frame()));
    assert!(on_screen.is_owed());
}
