use geometry::Point;
use host_contract::{HitKind, ScrollAxis};
use host_ios::SheetFingers;

const FINGER: usize = 1;
const OTHER_FINGER: usize = 2;
const NO_SCROLLER: [ScrollAxis; 0] = [];

#[test]
fn a_finger_that_goes_down_the_sheet_leaves_the_platform_its_drag() {
    let mut fingers = SheetFingers::default();
    fingers.went_down(
        FINGER,
        Point::new(100.0, 20.0),
        HitKind::Background,
        &NO_SCROLLER,
    );

    fingers.moved(FINGER, Point::new(104.0, 60.0));

    assert!(fingers.let_the_sheet_be_dragged());
}

#[test]
fn a_finger_that_went_across_first_keeps_the_sheet_from_the_platform_until_it_lifts() {
    let mut fingers = SheetFingers::default();
    fingers.went_down(
        FINGER,
        Point::new(100.0, 100.0),
        HitKind::Background,
        &NO_SCROLLER,
    );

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
    fingers.went_down(
        FINGER,
        Point::new(100.0, 100.0),
        HitKind::Background,
        &NO_SCROLLER,
    );

    fingers.moved(FINGER, Point::new(103.0, 101.0));
    fingers.moved(FINGER, Point::new(103.0, 140.0));

    assert!(fingers.let_the_sheet_be_dragged());
}

#[test]
fn a_finger_that_started_down_the_sheet_leaves_it_the_platforms_when_it_turns_sideways() {
    let mut fingers = SheetFingers::default();
    fingers.went_down(
        FINGER,
        Point::new(100.0, 100.0),
        HitKind::Background,
        &NO_SCROLLER,
    );

    fingers.moved(FINGER, Point::new(101.0, 140.0));
    fingers.moved(FINGER, Point::new(300.0, 140.0));

    assert!(fingers.let_the_sheet_be_dragged());
}

#[test]
fn a_finger_on_a_view_that_keeps_pans_keeps_the_sheet_however_it_goes() {
    let mut fingers = SheetFingers::default();
    fingers.went_down(
        FINGER,
        Point::new(100.0, 100.0),
        HitKind::Background,
        &NO_SCROLLER,
    );
    fingers.went_down(
        OTHER_FINGER,
        Point::new(200.0, 100.0),
        HitKind::KeepsPans,
        &NO_SCROLLER,
    );

    fingers.moved(OTHER_FINGER, Point::new(200.0, 160.0));
    assert!(!fingers.let_the_sheet_be_dragged());

    fingers.lifted(OTHER_FINGER);
    assert!(fingers.let_the_sheet_be_dragged());
}

#[test]
fn a_finger_on_a_control_keeps_every_pan_unless_a_scroller_lies_under_it() {
    let mut fingers = SheetFingers::default();
    let place = Point::new(100.0, 100.0);

    fingers.went_down(FINGER, place, HitKind::Control, &NO_SCROLLER);
    assert!(!fingers.let_the_sheet_be_dragged());
    assert!(!fingers.let_a_scroller_pan(ScrollAxis::Vertical));

    fingers.went_down(FINGER, place, HitKind::Control, &[ScrollAxis::Vertical]);
    assert!(fingers.let_a_scroller_pan(ScrollAxis::Vertical));
}

#[test]
fn a_finger_over_a_scroller_that_scrolls_down_leaves_the_sheet_to_that_scrollers_pan() {
    let mut fingers = SheetFingers::default();
    let place = Point::new(100.0, 100.0);

    for kind in [HitKind::Background, HitKind::Control] {
        fingers.went_down(FINGER, place, kind, &[ScrollAxis::Vertical]);
        fingers.moved(FINGER, Point::new(100.0, 140.0));
        assert!(!fingers.let_the_sheet_be_dragged(), "{kind:?}");
        assert!(fingers.let_a_scroller_pan(ScrollAxis::Vertical), "{kind:?}");
    }

    fingers.went_down(
        FINGER,
        place,
        HitKind::Background,
        &[ScrollAxis::Horizontal],
    );
    assert!(fingers.let_the_sheet_be_dragged());
}

#[test]
fn a_finger_on_text_over_a_scroller_which_pans_from_no_text_leaves_the_sheet_its_own_drag() {
    let mut fingers = SheetFingers::default();
    fingers.went_down(
        FINGER,
        Point::new(100.0, 100.0),
        HitKind::Text,
        &[ScrollAxis::Vertical],
    );
    fingers.note_on_the_text(FINGER);

    fingers.moved(FINGER, Point::new(100.0, 140.0));

    assert!(fingers.let_the_sheet_be_dragged());
}

#[test]
fn a_view_over_a_scroller_that_keeps_pans_keeps_them_from_it_too() {
    for kind in [HitKind::KeepsPans, HitKind::Toolbar] {
        let mut fingers = SheetFingers::default();
        fingers.went_down(
            FINGER,
            Point::new(100.0, 100.0),
            kind,
            &[ScrollAxis::Vertical],
        );

        assert!(!fingers.let_the_sheet_be_dragged(), "{kind:?}");
        assert!(
            !fingers.let_a_scroller_pan(ScrollAxis::Vertical),
            "{kind:?}"
        );
    }
}

#[test]
fn a_finger_on_a_selection_handle_keeps_the_sheet_and_its_scroller_from_panning() {
    let mut fingers = SheetFingers::default();
    fingers.went_down(
        FINGER,
        Point::new(100.0, 170.0),
        HitKind::SelectionHandle,
        &[ScrollAxis::Vertical],
    );
    fingers.note_on_the_text(FINGER);

    fingers.moved(FINGER, Point::new(101.0, 230.0));
    assert!(!fingers.let_the_sheet_be_dragged());
    assert!(!fingers.let_a_scroller_pan(ScrollAxis::Vertical));

    fingers.lifted(FINGER);
    assert!(fingers.let_the_sheet_be_dragged());
    assert!(fingers.let_a_scroller_pan(ScrollAxis::Vertical));
}

#[test]
fn a_finger_that_went_across_leaves_a_scroller_that_scrolls_sideways_its_pan() {
    let mut fingers = SheetFingers::default();
    fingers.went_down(
        FINGER,
        Point::new(100.0, 100.0),
        HitKind::Background,
        &[ScrollAxis::Horizontal],
    );

    fingers.moved(FINGER, Point::new(112.0, 103.0));

    assert!(!fingers.let_the_sheet_be_dragged());
    assert!(fingers.let_a_scroller_pan(ScrollAxis::Horizontal));
}

#[test]
fn a_finger_that_went_across_and_turned_down_keeps_a_scroller_that_scrolls_down_from_panning() {
    let mut fingers = SheetFingers::default();
    fingers.went_down(
        FINGER,
        Point::new(100.0, 100.0),
        HitKind::Control,
        &[ScrollAxis::Vertical],
    );

    fingers.moved(FINGER, Point::new(107.0, 104.0));
    fingers.moved(FINGER, Point::new(107.5, 109.0));

    assert!(!fingers.let_a_scroller_pan(ScrollAxis::Vertical));
}

#[test]
fn a_finger_that_drifted_across_plain_content_leaves_a_scroller_that_scrolls_down_its_pan() {
    let mut fingers = SheetFingers::default();
    fingers.went_down(
        FINGER,
        Point::new(100.0, 100.0),
        HitKind::Background,
        &[ScrollAxis::Vertical],
    );

    fingers.moved(FINGER, Point::new(107.0, 104.0));
    fingers.moved(FINGER, Point::new(107.5, 130.0));

    assert!(!fingers.let_the_sheet_be_dragged());
    assert!(fingers.let_a_scroller_pan(ScrollAxis::Vertical));
}

#[test]
fn a_finger_on_the_text_is_not_passed_to_the_app_by_the_sheet_too_until_it_lifted() {
    let mut fingers = SheetFingers::default();
    assert!(fingers.sheet_passes_on(FINGER));

    fingers.went_down(
        FINGER,
        Point::new(100.0, 168.0),
        HitKind::Text,
        &[ScrollAxis::Vertical],
    );
    fingers.note_on_the_text(FINGER);
    fingers.went_down(
        OTHER_FINGER,
        Point::new(100.0, 40.0),
        HitKind::Control,
        &[ScrollAxis::Vertical],
    );
    assert!(!fingers.sheet_passes_on(FINGER));
    assert!(fingers.sheet_passes_on(OTHER_FINGER));
    fingers.moved(FINGER, Point::new(100.0, 180.0));
    assert!(!fingers.sheet_passes_on(FINGER));

    fingers.lifted(FINGER);
    assert!(fingers.sheet_passes_on(FINGER));
}
