use geometry::{Point, Rect, Size};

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
