use std::cell::Cell;
use std::rc::Rc;

use geometry::{Point, Rect, Size};
use host_apple::{ChildScrollView, ChildScrollViews, ScrollViewPlace, ScrollerHost};
use host_contract::{ScrollerMotion, ScrollerName, SheetArea, TextInputRequest};
use host_test_apps::{ControlsApp, POINT_IN_SHEET_CLOSE_BUTTON, POINT_IN_SHEET_FIELD};

use crate::support::{
    LATER, SHEET, lay_out, opening_the_sheet_from_the_pages_field, tap,
    with_the_focus_in_the_sheets_field,
};

const KEYBOARD: Rect = Rect::new(Point::new(0.0, 476.0), Size::new(375.0, 336.0));
const SHEET_SCROLLER: ScrollerName = ScrollerName("page sheet");
const HEIGHT_OF_SHEET_UNDER_KEYBOARD: f32 = 336.0;
const SHEET_GROWN_FOR_THE_KEYBOARD: SheetArea = SheetArea {
    size: Size::new(375.0, 536.0),
    ..SHEET
};

struct ScrollViewAtItsTop {
    motion: Rc<Cell<ScrollerMotion>>,
}

impl ChildScrollView for ScrollViewAtItsTop {
    fn scroller_offset(&self) -> f64 {
        0.0
    }

    fn motion(&self) -> ScrollerMotion {
        self.motion.get()
    }

    fn take_away(&self) {}
}

fn offset_of_sheet_scroller(host: &mut ScrollerHost<ControlsApp>) -> Option<f64> {
    host.take_scroller_changes();
    (host.scrollers().into_iter())
        .find(|scroller| scroller.name == SHEET_SCROLLER)
        .map(|scroller| scroller.scroller_offset)
}

fn covered_foot_of_sheet(host: &ScrollerHost<ControlsApp>) -> Option<f32> {
    host.state().sheet.map(|sheet| sheet.covered.bottom)
}

fn raise_keyboard_over_sheet(host: &mut ScrollerHost<ControlsApp>) {
    host.set_keyboard(Some(KEYBOARD), LATER);
    host.set_sheet_under_keyboard(
        SHEET_GROWN_FOR_THE_KEYBOARD,
        HEIGHT_OF_SHEET_UNDER_KEYBOARD,
        LATER,
    );
    lay_out(host);
}

#[test]
fn the_text_input_lies_in_the_sheet_while_a_field_there_has_the_focus() {
    let host = with_the_focus_in_the_sheets_field();

    assert!(host.text_input_lies_in_sheet());
}

#[test]
fn the_text_input_lies_in_the_app_area_again_once_the_app_closed_the_sheet() {
    let mut host = with_the_focus_in_the_sheets_field();

    tap(&mut host, POINT_IN_SHEET_CLOSE_BUTTON);

    assert!(!host.text_input_lies_in_sheet());
}

#[test]
fn the_text_input_lies_in_the_app_area_again_once_the_person_dismissed_the_sheet() {
    let mut host = with_the_focus_in_the_sheets_field();

    host.dismiss_sheet(LATER);
    lay_out(&mut host);

    assert!(!host.text_input_lies_in_sheet());
}

#[test]
fn the_platform_hears_that_the_caret_moved_as_the_sheets_scroller_scrolls_the_field() {
    let mut host = with_the_focus_in_the_sheets_field();
    let caret = |host: &mut ScrollerHost<ControlsApp>| {
        host.with_text_input_at(LATER, |document| document.caret_rect(0).origin.y)
    };
    let before = caret(&mut host).unwrap_or_default();

    let place = ScrollViewPlace {
        scroller: SHEET_SCROLLER,
        scroller_offset: 30.0,
        motion: ScrollerMotion::Dragging,
    };
    host.move_scroller(place, LATER);
    host.frame(LATER);

    let told = host.take_text_input_requests();
    assert!(
        matches!(told[..], [TextInputRequest::Changed(changes)] if changes.geometry),
        "{told:?}"
    );
    let moved_up_by = before - caret(&mut host).unwrap_or_default();
    assert!((moved_up_by - 30.0).abs() < 0.01, "{moved_up_by}");
}

#[test]
fn a_keyboard_for_a_field_of_the_sheet_is_told_in_the_sheet_area_alone() {
    let mut host = with_the_focus_in_the_sheets_field();

    raise_keyboard_over_sheet(&mut host);

    assert_eq!(host.state().area.keyboard, None);
    assert_eq!(covered_foot_of_sheet(&host), Some(336.0));

    host.set_keyboard(None, LATER);
    host.set_sheet_under_keyboard(SHEET, 0.0, LATER);
    assert_eq!(host.state().area.keyboard, None);
    assert_eq!(covered_foot_of_sheet(&host), Some(34.0));
}

#[test]
fn a_keyboard_lower_than_the_home_indicator_leaves_the_sheets_foot_as_unsafe_as_it_was() {
    let mut host = with_the_focus_in_the_sheets_field();

    host.set_sheet_under_keyboard(SHEET, 20.0, LATER);

    assert_eq!(covered_foot_of_sheet(&host), Some(34.0));
}

#[test]
fn the_sheets_field_stays_above_the_keyboard_as_it_rises() {
    let mut host = with_the_focus_in_the_sheets_field();

    let feet_of_the_caret = [60.0, 120.0, 180.0].map(|height_under_keyboard| {
        host.set_sheet_under_keyboard(SHEET, height_under_keyboard, LATER);
        lay_out(&mut host);
        host.with_text_input_at(LATER, |document| {
            let caret = document.caret_rect(0);
            caret.origin.y + caret.size.height
        })
    });

    assert_eq!(
        feet_of_the_caret,
        [Some(8359.0), Some(8299.0), Some(8239.0)]
    );
}

#[test]
fn a_keyboard_up_for_the_page_is_told_in_the_app_area_until_the_sheets_field_has_the_text_input() {
    let mut host = opening_the_sheet_from_the_pages_field();
    host.set_keyboard(Some(KEYBOARD), LATER);
    host.set_sheet_under_keyboard(SHEET, 200.0, LATER);
    lay_out(&mut host);
    assert_eq!(host.state().area.keyboard, Some(KEYBOARD));
    assert_eq!(covered_foot_of_sheet(&host), Some(34.0));

    tap(&mut host, POINT_IN_SHEET_FIELD);

    assert_eq!(host.state().area.keyboard, None);
    assert_eq!(covered_foot_of_sheet(&host), Some(200.0));
}

#[test]
fn a_keyboard_still_up_once_the_app_closed_the_sheet_is_told_in_the_app_area() {
    let mut host = with_the_focus_in_the_sheets_field();
    raise_keyboard_over_sheet(&mut host);

    tap(&mut host, POINT_IN_SHEET_CLOSE_BUTTON);

    assert_eq!(host.state().sheet, None);
    assert_eq!(host.state().area.keyboard, Some(KEYBOARD));
}

#[test]
fn a_dismissed_sheets_keyboard_is_told_in_the_app_area_once_the_page_has_the_text_input() {
    let mut host = with_the_focus_in_the_sheets_field();
    raise_keyboard_over_sheet(&mut host);

    host.dismiss_sheet(LATER);
    assert_eq!(host.state().area.keyboard, None);

    lay_out(&mut host);
    assert_eq!(host.state().area.keyboard, Some(KEYBOARD));
}

#[test]
fn a_keyboard_that_moves_after_the_sheet_is_gone_brings_no_sheet_back() {
    let leave_sheet: [fn(&mut ScrollerHost<ControlsApp>); 2] = [
        |host| tap(host, POINT_IN_SHEET_CLOSE_BUTTON),
        |host| {
            host.dismiss_sheet(LATER);
            lay_out(host);
        },
    ];
    for leave in leave_sheet {
        let mut host = with_the_focus_in_the_sheets_field();
        raise_keyboard_over_sheet(&mut host);
        leave(&mut host);

        host.set_keyboard(None, LATER);

        assert_eq!(host.state().sheet, None);
        assert_eq!(host.state().area.keyboard, None);
    }
}

#[test]
fn a_sheet_dragged_down_from_its_scrollers_top_with_the_keyboard_up_leaves_the_scroller_at_its_top()
{
    let mut host = with_the_focus_in_the_sheets_field();
    host.set_sheet_under_keyboard(SHEET, 120.0, LATER);
    lay_out(&mut host);
    assert!(offset_of_sheet_scroller(&mut host).is_some_and(|offset| offset > 0.0));
    let motion = Rc::new(Cell::new(ScrollerMotion::Settled));
    let mut children = ChildScrollViews::default();
    for scroller in host.scrollers() {
        if scroller.name == SHEET_SCROLLER {
            let _ = children.set(&scroller, || ScrollViewAtItsTop {
                motion: Rc::clone(&motion),
            });
        }
    }
    children.report(&mut host, LATER);
    lay_out(&mut host);
    assert_eq!(offset_of_sheet_scroller(&mut host), Some(0.0));

    motion.set(ScrollerMotion::Dragging);
    children.report_with_sheet(&mut host, SHEET, 130.0, LATER);
    lay_out(&mut host);

    assert_eq!(offset_of_sheet_scroller(&mut host), Some(0.0));
}
