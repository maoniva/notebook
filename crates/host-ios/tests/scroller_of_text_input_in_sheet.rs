use geometry::{Point, Rect, Size};
use host_apple::{ScrollViewPlace, ScrollerHost};
use host_contract::{
    Capitalize, HostEventKind, HostRequest, InputContentType, ReturnKey, ScrollAxis, ScrollBar,
    Scroller, ScrollerMotion, ScrollerMove, ScrollerName, SheetArea, TextInputRequest,
};
use host_test_apps::DocumentApp;

use crate::support::{AT_START, LATER, SHEET, starting_on_a_phone};

const UPPER: ScrollerName = ScrollerName("upper");
const LOWER: ScrollerName = ScrollerName("lower");

const fn scroller_from(name: ScrollerName, top: f32, height: f32) -> Scroller {
    Scroller {
        name,
        axis: ScrollAxis::Vertical,
        region: Rect::new(
            SheetArea::in_app_area_coordinates(Point::new(0.0, top)),
            Size::new(375.0, height),
        ),
        extent: 600.0,
        scroller_offset: 0.0,
        scroll_bar: ScrollBar::Shown,
        moved: ScrollerMove::Jump,
    }
}

fn with_text_in_sheet(
    text_top: f32,
    scrolls_with: ScrollerName,
    scrollers: Vec<Scroller>,
) -> ScrollerHost<DocumentApp> {
    let started = TextInputRequest::Start {
        content_type: InputContentType {
            multiline: false,
            autocorrect: false,
            spellcheck: false,
            capitalize: Capitalize::None,
            return_key: ReturnKey::Done,
        },
        scroller: None,
    };
    let top = SheetArea::in_app_area_coordinates(Point::new(0.0, text_top)).y;
    let app = DocumentApp::holding("word", (0, 4))
        .scrolling_with(scrolls_with, top)
        .responding(move |kind| match kind {
            HostEventKind::Started(_) => vec![HostRequest::ShowSheet { height: 200.0 }],
            HostEventKind::StateChanged(state) if state.sheet.is_some() => {
                (scrollers.iter().copied().map(HostRequest::SetScroller))
                    .chain([HostRequest::TextInput(started)])
                    .collect()
            }
            _ => Vec::new(),
        });
    let mut host = ScrollerHost::new(app, starting_on_a_phone(), AT_START);
    host.take_sheet_change();
    host.set_sheet(SHEET, LATER);
    host.take_text_input_requests();
    host.take_scroller_changes();
    host
}

fn scroller_once_scrolled_to(
    host: &mut ScrollerHost<DocumentApp>,
    scroller: ScrollerName,
    scroller_offset: f64,
) -> Option<ScrollerName> {
    let place = ScrollViewPlace {
        scroller,
        scroller_offset,
        motion: ScrollerMotion::Settled,
    };
    host.move_scroller(place, LATER);
    host.scroller_of_text_input_in_sheet()
        .map(|scroller| scroller.name)
}

#[test]
fn a_scroller_under_a_fixed_header_goes_on_scrolling_a_field_that_went_under_the_header() {
    let mut host = with_text_in_sheet(120.0, LOWER, vec![scroller_from(LOWER, 40.0, 160.0)]);

    for offset in [0.0, 100.0, 300.0] {
        assert_eq!(
            scroller_once_scrolled_to(&mut host, LOWER, offset),
            Some(LOWER),
            "{offset}"
        );
    }
}

#[test]
fn a_field_scrolled_into_the_place_of_another_scroller_keeps_its_own() {
    let mut host = with_text_in_sheet(
        120.0,
        LOWER,
        vec![
            scroller_from(UPPER, 0.0, 100.0),
            scroller_from(LOWER, 100.0, 100.0),
        ],
    );

    assert_eq!(
        scroller_once_scrolled_to(&mut host, LOWER, 70.0),
        Some(LOWER)
    );
}

#[test]
fn no_scroller_scrolls_a_field_in_the_sheets_fixed_header() {
    let mut host = with_text_in_sheet(10.0, UPPER, vec![scroller_from(LOWER, 40.0, 160.0)]);

    assert_eq!(scroller_once_scrolled_to(&mut host, LOWER, 50.0), None);
}

#[test]
fn a_field_that_took_the_text_input_out_of_sight_keeps_the_scroller_that_brought_it_into_sight() {
    let mut host = with_text_in_sheet(220.0, LOWER, vec![scroller_from(LOWER, 40.0, 160.0)]);

    let found =
        [0.0, 100.0, 200.0].map(|offset| scroller_once_scrolled_to(&mut host, LOWER, offset));

    assert_eq!(found, [None, Some(LOWER), Some(LOWER)]);
}
