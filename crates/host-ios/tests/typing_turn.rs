use host_ios::TypingTurn;

#[test]
fn a_turn_with_typing_lays_out_before_its_commit() {
    let mut turn = TypingTurn::default();

    turn.note_typing();

    assert!(turn.lays_out_before_commit());
}

#[test]
fn a_turn_without_typing_leaves_the_layout_pass_to_uikit() {
    let mut turn = TypingTurn::default();

    assert!(!turn.lays_out_before_commit());
}

#[test]
fn typing_lays_out_before_one_commit_only() {
    let mut turn = TypingTurn::default();

    turn.note_typing();
    turn.note_typing();

    assert!(turn.lays_out_before_commit());
    assert!(!turn.lays_out_before_commit());
}
