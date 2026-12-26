use host_apple::{AfterFailedFrames, FailedFrames};

fn frame_with_skias_commands_ending(failures: &mut FailedFrames, failed: bool) {
    failures.start_frame();
    let skias = failures.commands_made();
    let presenting = failures.commands_made();
    failures.end_frame(true);
    let _ = failures.commands_ended(Some(skias), failed);
    let _ = failures.commands_ended(Some(presenting), false);
}

#[test]
fn a_frame_whose_commands_all_completed_asks_for_nothing() {
    let mut failures = FailedFrames::default();

    frame_with_skias_commands_ending(&mut failures, false);

    assert_eq!(failures.take_answer(), None);
}

#[test]
fn a_frame_fails_when_skias_commands_do_though_those_that_present_it_complete() {
    let mut failures = FailedFrames::default();

    frame_with_skias_commands_ending(&mut failures, true);

    assert_eq!(failures.take_answer(), Some(AfterFailedFrames::DrawAgain));
    assert_eq!(failures.take_answer(), None, "told once");
}

#[test]
fn commands_that_fail_after_the_frame_was_presented_wake_the_host_once_until_it_answers() {
    let mut failures = FailedFrames::default();
    failures.start_frame();
    let first = failures.commands_made();
    let second = failures.commands_made();
    failures.end_frame(true);

    assert!(failures.commands_ended(Some(first), true));
    assert!(!failures.commands_ended(Some(second), true));
    assert_eq!(failures.take_answer(), Some(AfterFailedFrames::DrawAgain));
}

#[test]
fn the_third_frame_to_fail_in_a_row_is_not_drawn_again_at_once() {
    let mut failures = FailedFrames::default();
    let mut answers = Vec::new();

    for _ in 0..4 {
        frame_with_skias_commands_ending(&mut failures, true);
        answers.push(failures.take_answer());
    }

    assert_eq!(
        answers,
        [
            Some(AfterFailedFrames::DrawAgain),
            Some(AfterFailedFrames::DrawAgain),
            Some(AfterFailedFrames::WaitForTheApp),
            Some(AfterFailedFrames::WaitForTheApp),
        ]
    );
}

#[test]
fn a_frame_that_succeeds_starts_the_count_of_failed_frames_again() {
    let mut failures = FailedFrames::default();
    for _ in 0..3 {
        frame_with_skias_commands_ending(&mut failures, true);
    }
    assert_eq!(
        failures.take_answer(),
        Some(AfterFailedFrames::WaitForTheApp)
    );

    frame_with_skias_commands_ending(&mut failures, false);
    frame_with_skias_commands_ending(&mut failures, true);

    assert_eq!(failures.take_answer(), Some(AfterFailedFrames::DrawAgain));
}

#[test]
fn a_frame_not_presented_does_not_start_the_count_again() {
    let mut failures = FailedFrames::default();
    for _ in 0..3 {
        frame_with_skias_commands_ending(&mut failures, true);
    }

    failures.start_frame();
    let commands = failures.commands_made();
    failures.end_frame(false);
    let _ = failures.commands_ended(Some(commands), false);

    assert_eq!(
        failures.take_answer(),
        Some(AfterFailedFrames::WaitForTheApp)
    );
}

#[test]
fn commands_that_fail_between_two_frames_count_as_a_failed_frame() {
    let mut failures = FailedFrames::default();
    frame_with_skias_commands_ending(&mut failures, false);

    let of_a_warm_up = failures.commands_made();
    let _ = failures.commands_ended(Some(of_a_warm_up), true);

    assert_eq!(failures.take_answer(), Some(AfterFailedFrames::DrawAgain));
}

#[test]
fn a_frame_still_running_when_the_next_one_fails_starts_no_count_again_until_it_ends() {
    let mut failures = FailedFrames::default();
    for _ in 0..2 {
        frame_with_skias_commands_ending(&mut failures, true);
    }
    failures.start_frame();
    let still_running = failures.commands_made();
    failures.end_frame(true);

    frame_with_skias_commands_ending(&mut failures, true);
    assert_eq!(
        failures.take_answer(),
        Some(AfterFailedFrames::WaitForTheApp)
    );

    let _ = failures.commands_ended(Some(still_running), false);
    frame_with_skias_commands_ending(&mut failures, true);
    assert_eq!(failures.take_answer(), Some(AfterFailedFrames::DrawAgain));
}

#[test]
fn commands_made_before_the_rule_was_told_of_any_count_as_a_failed_frame() {
    let mut failures = FailedFrames::default();
    for _ in 0..2 {
        frame_with_skias_commands_ending(&mut failures, true);
    }

    let _ = failures.commands_ended(None, true);

    assert_eq!(
        failures.take_answer(),
        Some(AfterFailedFrames::WaitForTheApp)
    );
}

#[test]
fn a_frame_failed_by_two_command_buffers_is_answered_once() {
    let mut failures = FailedFrames::default();
    failures.start_frame();
    let skias = failures.commands_made();
    let presenting = failures.commands_made();
    failures.end_frame(true);

    let _ = failures.commands_ended(Some(skias), true);
    assert_eq!(failures.take_answer(), Some(AfterFailedFrames::DrawAgain));

    assert!(!failures.commands_ended(Some(presenting), true));
    assert_eq!(failures.take_answer(), None);
}

#[test]
fn commands_that_fail_between_frames_after_others_there_were_answered_are_answered_too() {
    let mut failures = FailedFrames::default();
    let first = failures.commands_made();
    let _ = failures.commands_ended(Some(first), true);
    assert_eq!(failures.take_answer(), Some(AfterFailedFrames::DrawAgain));

    let second = failures.commands_made();

    assert!(failures.commands_ended(Some(second), true));
    assert_eq!(failures.take_answer(), Some(AfterFailedFrames::DrawAgain));
}
