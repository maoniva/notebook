use geometry::Point;
use host_ios::SheetFingers;

const FINGER: usize = 1;
const OTHER_FINGER: usize = 2;

#[test]
fn a_finger_that_goes_down_the_sheet_leaves_the_platform_its_drag() {
    let mut fingers = SheetFingers::default();
    fingers.went_down(FINGER, Point::new(100.0, 20.0), false);

    fingers.moved(FINGER, Point::new(104.0, 60.0));

    assert!(fingers.let_the_sheet_be_dragged());
}

#[test]
fn a_finger_that_went_across_first_keeps_the_sheet_from_the_platform_until_it_lifts() {
    let mut fingers = SheetFingers::default();
    fingers.went_down(FINGER, Point::new(100.0, 100.0), false);

    fingers.moved(FINGER, Point::new(112.0, 103.0));
    assert!(!fingers.let_the_sheet_be_dragged());
    fingers.moved(FINGER, Point::new(112.0, 300.0));
    assert!(!fingers.let_the_sheet_be_dragged());

    fingers.lifted(FINGER);
    assert!(fingers.let_the_sheet_be_dragged());
}

#[test]
fn a_finger_that_trembles_a_few_points_sideways_has_not_gone_across() {
    let mut fingers = SheetFingers::default();
    fingers.went_down(FINGER, Point::new(100.0, 100.0), false);

    fingers.moved(FINGER, Point::new(103.0, 101.0));
    fingers.moved(FINGER, Point::new(103.0, 140.0));

    assert!(fingers.let_the_sheet_be_dragged());
}

#[test]
fn a_finger_that_started_down_the_sheet_leaves_it_the_platforms_when_it_turns_sideways() {
    let mut fingers = SheetFingers::default();
    fingers.went_down(FINGER, Point::new(100.0, 100.0), false);

    fingers.moved(FINGER, Point::new(101.0, 140.0));
    fingers.moved(FINGER, Point::new(300.0, 140.0));

    assert!(fingers.let_the_sheet_be_dragged());
}

#[test]
fn a_finger_on_a_view_that_keeps_pans_keeps_the_sheet_however_it_goes() {
    let mut fingers = SheetFingers::default();
    fingers.went_down(FINGER, Point::new(100.0, 100.0), false);
    fingers.went_down(OTHER_FINGER, Point::new(200.0, 100.0), true);

    fingers.moved(OTHER_FINGER, Point::new(200.0, 160.0));
    assert!(!fingers.let_the_sheet_be_dragged());

    fingers.lifted(OTHER_FINGER);
    assert!(fingers.let_the_sheet_be_dragged());
}
