use geometry::{Insets, Point, Rect, Size};
use host_contract::{ClippedPlace, PlatformViewSlot, SheetArea};

#[test]
fn the_sheet_area_lies_below_every_app_area() {
    let sheet = SheetArea {
        size: Size::new(390.0, 336.0),
        covered: Insets::default(),
    };

    assert_eq!(
        sheet.place(),
        Rect::new(Point::new(0.0, 8192.0), Size::new(390.0, 336.0))
    );
    assert_eq!(
        SheetArea::in_app_area_coordinates(Point::new(20.0, 24.0)),
        Point::new(20.0, 8216.0)
    );
    assert_eq!(
        SheetArea::from_app_area_coordinates(Point::new(20.0, 8216.0)),
        Point::new(20.0, 24.0)
    );
}

#[test]
fn a_finger_that_left_the_sheet_over_its_top_edge_is_still_told_from_one_in_the_app_area() {
    assert!(SheetArea::is_place_of(Point::new(20.0, 8216.0)));
    assert!(SheetArea::is_place_of(Point::new(20.0, 7600.0)));
    assert!(!SheetArea::is_place_of(Point::new(20.0, 860.0)));
}

#[test]
fn a_slot_in_the_sheet_area_is_given_from_the_sheet_s_own_corner() {
    let slot_at = |y| {
        let rect = Rect::new(Point::new(20.0, y), Size::new(60.0, 30.0));
        PlatformViewSlot::SelectionViews(ClippedPlace {
            rect,
            clip: rect,
            clip_corner_radius: 0.0,
        })
    };

    assert_eq!(
        SheetArea::slot_from_app_area_coordinates(slot_at(8216.0)),
        slot_at(24.0)
    );
}
