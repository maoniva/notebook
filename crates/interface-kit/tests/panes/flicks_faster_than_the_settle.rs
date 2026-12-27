use host_contract::PointerPhase;

use super::started;

#[test]
fn a_flick_faster_than_the_settle_would_carry_the_panes_does_not_shoot_past_its_goal() {
    let mut run = started();
    run.finger(PointerPhase::Down, 100.0, 0);
    run.finger(PointerPhase::Move, 120.0, 10);
    run.finger(PointerPhase::Move, 140.0, 20);
    run.finger(PointerPhase::Move, 240.0, 30);
    run.finger(PointerPhase::Up, 240.0, 30);
    let middles: Vec<f32> = [50, 60, 90, 150, 400]
        .into_iter()
        .map(|millis| run.middle_at(millis))
        .collect();
    assert_eq!(middles, [203.45, 237.16, 312.34, 384.06, 400.0]);
}

#[test]
fn a_fast_flick_moves_the_panes_nearer_their_resting_place_each_millisecond_and_never_past_it() {
    let mut run = started();
    run.finger(PointerPhase::Down, 100.0, 0);
    run.finger(PointerPhase::Move, 120.0, 10);
    run.finger(PointerPhase::Move, 140.0, 20);
    run.finger(PointerPhase::Move, 240.0, 30);
    run.finger(PointerPhase::Up, 240.0, 30);
    let middles: Vec<f32> = (30..=400).map(|millis| run.middle_at(millis)).collect();
    assert!(middles.is_sorted());
    assert_eq!(middles.last(), Some(&400.0));
    assert!(run.is_still());
}
