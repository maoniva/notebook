use std::time::Duration;

use host_contract::WindowGrowthMotion;
use host_macos::WindowGrowing;

const SIDEBAR_SPRING: WindowGrowthMotion = WindowGrowthMotion::Spring {
    response: Duration::from_millis(320),
    damping: 0.85,
};

fn rounded((left, right): (f64, f64)) -> (f64, f64) {
    (
        (left * 1000.0).round() / 1000.0,
        (right * 1000.0).round() / 1000.0,
    )
}

const fn millis(millis: u64) -> Duration {
    Duration::from_millis(millis)
}

#[test]
fn the_frame_s_edges_follow_the_sidebar_s_spring_and_settle_where_they_were_sent() {
    let growing = WindowGrowing::new((1000.0, 1200.0), 100.0, 200.0, SIDEBAR_SPRING);
    let edges: Vec<(f64, f64)> = [0, 16, 100, 300]
        .into_iter()
        .map(|at| rounded(growing.edges_at(millis(at))))
        .collect();
    assert_eq!(
        edges,
        vec![
            (1000.0, 1200.0),
            (995.871, 1208.258),
            (935.766, 1328.468),
            (899.373, 1401.254),
        ]
    );
    assert!(!growing.is_done_at(millis(500)));
    assert!(growing.is_done_at(millis(600)));
    assert_eq!(growing.edges_at(millis(600)), (900.0, 1400.0));
}

#[test]
fn a_growth_at_once_is_done_in_one_step() {
    let growing = WindowGrowing::new((1000.0, 1200.0), 0.0, 50.0, WindowGrowthMotion::AtOnce);
    assert!(growing.is_done_at(millis(0)));
    assert_eq!(growing.edges_at(millis(0)), (1000.0, 1250.0));
}

#[test]
fn a_second_growth_adds_to_what_is_left_of_the_first_from_where_the_edges_are() {
    let growing = WindowGrowing::new((1000.0, 1200.0), 100.0, 200.0, SIDEBAR_SPRING).widened(
        millis(100),
        0.0,
        50.0,
    );
    assert_eq!(rounded(growing.edges_at(millis(0))), (935.766, 1328.468));
    assert_eq!(growing.edges_at(millis(1000)), (900.0, 1450.0));
}
