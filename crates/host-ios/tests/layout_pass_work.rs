use host_ios::{AfterCommit, LayoutPassWork, OnePresentPerCommit};

#[test]
fn the_first_pass_of_a_commit_draws_and_applies_its_changes() {
    let mut presents = OnePresentPerCommit::new();

    assert_eq!(
        LayoutPassWork::choose(&mut presents, true),
        LayoutPassWork::DrawAndApply
    );
    presents.note_presented();
    assert_eq!(presents.end_commit(), AfterCommit::NothingHeld);
}

#[test]
fn a_pass_wanting_a_frame_after_one_was_presented_in_its_commit_waits_for_the_next_refresh() {
    let mut presents = OnePresentPerCommit::new();
    assert_eq!(
        LayoutPassWork::choose(&mut presents, true),
        LayoutPassWork::DrawAndApply
    );
    presents.note_presented();

    assert_eq!(
        LayoutPassWork::choose(&mut presents, true),
        LayoutPassWork::WaitForNextRefresh
    );
    assert_eq!(
        LayoutPassWork::choose(&mut presents, true),
        LayoutPassWork::WaitForNextRefresh
    );
    assert_eq!(presents.end_commit(), AfterCommit::LayOutAtNextRefresh);

    assert_eq!(
        LayoutPassWork::choose(&mut presents, true),
        LayoutPassWork::DrawAndApply
    );
}

#[test]
fn a_pass_wanting_no_frame_after_a_present_applies_its_changes_and_holds_nothing() {
    let mut presents = OnePresentPerCommit::new();
    presents.note_presented();

    assert_eq!(
        LayoutPassWork::choose(&mut presents, false),
        LayoutPassWork::DrawAndApply
    );
    assert_eq!(presents.end_commit(), AfterCommit::NothingHeld);
}
