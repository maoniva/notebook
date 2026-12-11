use host_contract::{Key, KeyEvent, KeyState, Modifiers};
use notebook_test_support::{
    Recipe, app_at_rest_with_both_sidebars, make_generated_library, time_unchanged_frames,
    time_unchanged_frames_on,
};

use crate::support::new_test_folder;

#[test]
fn a_frame_in_which_nothing_changed_is_timed_a_thousand_times() {
    let test_folder = new_test_folder();
    let path = test_folder.path().join("small.sqlite");
    make_generated_library(&Recipe::SMALL, &path).expect("the small library is made");
    let mut out = Vec::new();

    time_unchanged_frames(path, &mut out).expect("every frame draws nothing again");

    let written = String::from_utf8(out).expect("the times are words");
    let frames = written
        .lines()
        .filter(|line| line.starts_with("unchanged frame: ms="))
        .count();
    assert_eq!((frames, written.lines().count()), (1000, 1000));
}

#[test]
fn a_frame_that_draws_a_typed_letter_is_refused_rather_than_timed() {
    let test_folder = new_test_folder();
    let path = test_folder.path().join("small.sqlite");
    make_generated_library(&Recipe::SMALL, &path).expect("the small library is made");
    let mut host = app_at_rest_with_both_sidebars(path).expect("the app comes to rest");
    for state in [KeyState::Pressed, KeyState::Released] {
        host.send_key(KeyEvent {
            key: Key::Character("x".to_owned()),
            text: Some("x".to_owned()),
            state,
            repeat: false,
            modifiers: Modifiers::NONE,
        });
    }
    let mut out = Vec::new();

    let refusal = time_unchanged_frames_on(&mut host, &mut out).expect_err("a letter is drawn");

    assert!(
        refusal.contains("though nothing should have changed"),
        "{refusal}"
    );
    assert_eq!(out, Vec::<u8>::new());
}
