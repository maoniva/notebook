use host_contract::PointerPhase;

use super::{Asked, FIRST, LAST, MIDDLE, Run, started};

fn flicked_from_120_at_6000_a_second_at_30_ms() -> Run {
    let mut run = started();
    run.finger(PointerPhase::Down, 100.0, 0);
    run.finger(PointerPhase::Move, 120.0, 10);
    run.finger(PointerPhase::Move, 140.0, 20);
    run.finger(PointerPhase::Move, 240.0, 30);
    run.finger(PointerPhase::Up, 240.0, 30);
    run
}

#[test]
fn a_flick_faster_than_the_settle_would_carry_the_panes_does_not_shoot_past_its_goal() {
    let mut run = flicked_from_120_at_6000_a_second_at_30_ms();
    let middles: Vec<f32> = [50, 60, 90, 150, 400]
        .into_iter()
        .map(|millis| run.middle_at(millis))
        .collect();
    assert_eq!(middles, [203.45, 237.16, 312.34, 384.06, 400.0]);
}

#[test]
fn a_fast_flick_moves_the_panes_nearer_their_resting_place_each_millisecond_and_never_past_it() {
    let mut run = flicked_from_120_at_6000_a_second_at_30_ms();
    let middles: Vec<f32> = (30..=400).map(|millis| run.middle_at(millis)).collect();
    assert!(middles.is_sorted());
    assert_eq!(middles.last(), Some(&400.0));
    assert!(run.is_still());
}

#[test]
fn a_fast_flick_away_from_the_pane_the_panes_head_for_never_carries_them_past_the_first_pane() {
    let mut run = started();
    run.ask(Asked::JumpTo(FIRST), 0);
    run.ask(Asked::Show(LAST), 0);
    assert_eq!(run.middle_at(5), 398.05);
    run.finger(PointerPhase::Down, 200.0, 5);
    run.finger(PointerPhase::Move, 188.0, 10);
    run.finger(PointerPhase::Move, 122.0, 20);
    run.finger(PointerPhase::Move, 123.0, 100);
    run.finger(PointerPhase::Move, 183.0, 110);
    let up = run.finger(PointerPhase::Up, 183.0, 110);
    assert_eq!(up.settled(), Some(MIDDLE));
    let furthest = (110..=600)
        .map(|millis| run.middle_at(millis))
        .fold(0.0, f32::max);
    assert_eq!(furthest, 393.05);
    assert_eq!(run.middle_at(600), 0.0);
}

#[test]
fn the_middle_pane_shown_while_a_fast_flick_nears_the_first_turns_the_panes_back_at_once() {
    let mut run = flicked_from_120_at_6000_a_second_at_30_ms();
    assert_eq!(run.middle_at(150), 384.06);
    run.ask(Asked::Show(MIDDLE), 150);
    let furthest = (150..=600)
        .map(|millis| run.middle_at(millis))
        .fold(0.0, f32::max);
    assert_eq!(furthest, 384.06);
    assert_eq!(run.middle_at(600), 0.0);
}
