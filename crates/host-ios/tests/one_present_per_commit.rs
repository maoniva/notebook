use host_ios::{AfterCommit, OnePresentPerCommit, PresentChoice};

#[test]
fn frames_of_successive_commits_are_each_presented_at_once() {
    let mut presents = OnePresentPerCommit::default();

    assert_eq!(presents.choose(), PresentChoice::PresentNow);
    presents.note_presented();
    assert_eq!(presents.end_commit(), AfterCommit::NothingHeld);
    assert_eq!(presents.choose(), PresentChoice::PresentNow);
    presents.note_presented();
    assert_eq!(presents.end_commit(), AfterCommit::NothingHeld);
}

#[test]
fn a_second_frame_within_one_commit_is_held_and_presented_at_the_next_refresh() {
    let mut presents = OnePresentPerCommit::default();

    assert_eq!(presents.choose(), PresentChoice::PresentNow);
    presents.note_presented();
    assert_eq!(presents.choose(), PresentChoice::HoldForNextRefresh);
    assert_eq!(presents.choose(), PresentChoice::HoldForNextRefresh);
    assert_eq!(presents.end_commit(), AfterCommit::LayOutAtNextRefresh);

    assert_eq!(presents.choose(), PresentChoice::PresentNow);
    presents.note_presented();
    assert_eq!(presents.end_commit(), AfterCommit::NothingHeld);
}

#[test]
fn a_frame_that_did_not_reach_the_layer_does_not_hold_the_next_in_its_commit() {
    let mut presents = OnePresentPerCommit::default();

    assert_eq!(presents.choose(), PresentChoice::PresentNow);
    assert_eq!(presents.choose(), PresentChoice::PresentNow);
    presents.note_presented();
    assert_eq!(presents.end_commit(), AfterCommit::NothingHeld);
}

#[test]
fn a_held_frame_is_known_until_its_commit_ends() {
    let mut presents = OnePresentPerCommit::default();

    presents.note_presented();
    assert!(!presents.holds_frame_for_next_refresh());
    assert_eq!(presents.choose(), PresentChoice::HoldForNextRefresh);
    assert!(presents.holds_frame_for_next_refresh());
    assert_eq!(presents.end_commit(), AfterCommit::LayOutAtNextRefresh);
    assert!(!presents.holds_frame_for_next_refresh());
}

#[test]
fn a_frame_found_already_on_screen_holds_the_next_wanted_in_its_commit_for_the_next_refresh() {
    let mut presents = OnePresentPerCommit::default();

    assert_eq!(presents.choose(), PresentChoice::PresentNow);
    presents.note_already_on_screen();
    assert_eq!(presents.choose(), PresentChoice::HoldForNextRefresh);
    assert!(presents.holds_frame_for_next_refresh());
    assert_eq!(presents.end_commit(), AfterCommit::LayOutAtNextRefresh);

    assert_eq!(presents.choose(), PresentChoice::PresentNow);
}
