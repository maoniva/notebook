use geometry::{Edges, Point, Rect, Size};

const BAR: Rect = Rect::new(Point::new(16.0, 286.0), Size::new(358.0, 50.0));

const fn rect(x: f32, y: f32, width: f32, height: f32) -> Rect {
    Rect::new(Point::new(x, y), Size::new(width, height))
}

#[test]
fn two_rectangles_share_the_part_where_both_lie() {
    assert_eq!(
        BAR.overlap(rect(-2.0, 292.0, 60.0, 38.0)),
        Some(rect(16.0, 292.0, 42.0, 38.0))
    );
    assert_eq!(
        rect(148.0, 292.0, 60.0, 38.0).overlap(BAR),
        Some(rect(148.0, 292.0, 60.0, 38.0))
    );
}

#[test]
fn rectangles_that_only_touch_share_nothing() {
    assert_eq!(BAR.overlap(rect(-44.0, 292.0, 60.0, 38.0)), None);
    assert_eq!(BAR.overlap(rect(-52.0, 292.0, 60.0, 38.0)), None);
    assert_eq!(BAR.overlap(rect(100.0, 336.0, 60.0, 38.0)), None);
}

#[test]
fn a_rectangle_holds_another_only_wholly_inside_it_edges_included() {
    assert!(BAR.holds(rect(148.0, 292.0, 60.0, 38.0)));
    assert!(BAR.holds(BAR));
    assert!(!BAR.holds(rect(-2.0, 292.0, 60.0, 38.0)));
    assert!(!BAR.holds(rect(330.0, 292.0, 60.0, 38.0)));
}

#[test]
fn two_rectangles_together_cover_the_smallest_rectangle_that_holds_both() {
    assert_eq!(
        BAR.union(rect(-2.0, 292.0, 60.0, 38.0)),
        rect(-2.0, 286.0, 376.0, 50.0)
    );
    assert_eq!(
        rect(400.0, 10.0, 10.0, 10.0).union(BAR),
        rect(16.0, 10.0, 394.0, 326.0)
    );
}

#[test]
fn a_rectangle_holds_another_within_some_slack_past_its_edges() {
    assert!(BAR.holds_within(rect(15.996, 286.0, 358.008, 50.0), 0.005));
    assert!(!BAR.holds_within(rect(15.99, 286.0, 358.0, 50.0), 0.005));
    assert!(!BAR.holds_within(rect(16.0, 286.0, 358.0, 50.01), 0.005));
}

#[test]
fn rectangles_are_near_when_their_corners_and_sizes_are_each_within_some_slack() {
    assert!(BAR.near(rect(16.004, 285.996, 357.996, 50.004), 0.005));
    assert!(!BAR.near(rect(16.01, 286.0, 358.0, 50.0), 0.005));
    assert!(!BAR.near(rect(16.0, 286.0, 358.0, 49.99), 0.005));
}

#[test]
fn a_point_moved_by_a_vector_lies_that_far_away_and_vectors_add_and_turn_back() {
    use geometry::Vector;

    assert_eq!(
        Point::new(16.0, 286.0).moved_by(Vector::new(4.0, -6.5)),
        Point::new(20.0, 279.5)
    );
    assert_eq!(
        Vector::new(4.0, -6.5).plus(Vector::new(1.0, 0.5)),
        Vector::new(5.0, -6.0)
    );
    assert_eq!(Vector::new(4.0, -6.5).reversed(), Vector::new(-4.0, 6.5));
}

#[test]
fn a_rectangle_moved_by_a_vector_keeps_its_size() {
    use geometry::Vector;

    assert_eq!(
        BAR.moved_by(Vector::new(-16.0, 0.5)),
        rect(0.0, 286.5, 358.0, 50.0)
    );
}

#[test]
fn the_part_of_a_rectangle_inside_a_region_is_empty_at_the_region_s_corner_when_they_share_none() {
    let region = rect(20.0, 30.0, 40.0, 50.0);

    assert_eq!(
        rect(0.0, 0.0, 30.0, 40.0).part_inside(region),
        rect(20.0, 30.0, 10.0, 10.0)
    );
    assert_eq!(
        rect(0.0, 0.0, 20.0, 40.0).part_inside(region),
        rect(20.0, 30.0, 0.0, 0.0)
    );
}

#[test]
fn parts_cut_by_one_edge_between_pixels_are_equal_by_their_edges() {
    let area = rect(2.0, 0.1, 10.0, 0.7).edges();
    let taller = rect(0.0, 0.1, 40.0, 90.0).edges();
    let shared = Edges {
        left: 2.0,
        top: 0.1,
        right: 12.0,
        bottom: 0.8,
    };

    assert_eq!(area.overlap(taller), Some(shared));
    assert_eq!(taller.overlap(area), Some(shared));
    assert_eq!(area.overlap(rect(12.0, 0.1, 5.0, 0.7).edges()), None);
}
