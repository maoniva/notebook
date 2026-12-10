use drawing::{Colour, DisplayList};
use geometry::{Insets, Point, Rect, Scale, Size};
use host_contract::{App, AppArea, Frame, HostTime};
use interface_kit::{StillViews, Theme, View};
use reactive_values::live_values;

use crate::bar_views::{fills_in, four_buttons_with_a_divider_among_them};
use crate::bar_views_scrolled::{NARROW_BAR, narrow_bar_of};
use crate::support::drawn;
use crate::view_tree::{Action, Values, frame_at, rect, started_app};

const WINDOW: Size = Size::new(400.0, 200.0);

fn still(set_up: impl FnOnce() -> View<Action>) -> StillViews<Action> {
    let area = AppArea {
        size: WINDOW,
        scale: Scale(1.0),
        covered: Insets::default(),
        keyboard: None,
        window_buttons: None,
    };
    StillViews::new(area, HostTime::default(), set_up)
}

fn whole_bar() -> View<Action> {
    interface_kit::bar(
        Theme::LIGHT,
        Point::new(100.0, 50.0),
        u8::MAX,
        four_buttons_with_a_divider_among_them(),
    )
}

fn narrow_bar() -> View<Action> {
    narrow_bar_of(120.0, None)
}

fn drawn_by(views: &mut StillViews<Action>) -> Frame {
    let mut display_list = DisplayList::new();
    views.draw(&mut display_list);
    Frame {
        size: WINDOW,
        scale: Scale(1.0),
        display_list,
    }
}

fn fills_drawn_by(views: &mut StillViews<Action>, colour: Colour) -> Vec<Rect> {
    fills_in(&drawn_by(views), colour)
}

#[test]
fn still_views_draw_as_an_app_s_views_do() {
    let mut app = started_app(|_: &Values| whole_bar(), WINDOW, 1.0);

    assert_eq!(
        drawn(&drawn_by(&mut still(whole_bar))),
        drawn(&app.draw_frame(frame_at(0)))
    );
}

#[test]
fn a_still_view_shown_hovered_and_another_shown_held_draw_so_without_a_pointer() {
    let mut views = still(whole_bar);
    let untouched = (
        fills_drawn_by(&mut views, Theme::LIGHT.hovered_fill),
        fills_drawn_by(&mut views, Theme::LIGHT.held_fill),
    );

    views.show_hovered("b button");
    views.show_held("u button");

    assert_eq!(untouched, (Vec::new(), Vec::new()));
    assert_eq!(
        fills_drawn_by(&mut views, Theme::LIGHT.hovered_fill),
        vec![rect(105.0, 55.0, 26.0, 26.0)]
    );
    assert_eq!(
        fills_drawn_by(&mut views, Theme::LIGHT.held_fill),
        vec![rect(170.0, 55.0, 26.0, 26.0)]
    );
}

#[test]
fn a_still_bar_is_drawn_scrolled_as_far_as_it_is_asked_and_no_further_than_its_end() {
    let mut views = still(narrow_bar);
    let on_fills = [20.0, 4.0, 10_000.0, 0.0].map(|offset| {
        views.scroll_to(NARROW_BAR, offset);
        fills_drawn_by(&mut views, Theme::LIGHT.on_fill)
    });

    assert_eq!(
        on_fills,
        [
            vec![rect(113.0, 55.0, 26.0, 26.0)],
            vec![rect(129.0, 55.0, 26.0, 26.0)],
            vec![rect(97.0, 55.0, 26.0, 26.0)],
            vec![rect(133.0, 55.0, 26.0, 26.0)],
        ]
    );
}

#[test]
fn still_views_leave_no_values_behind_and_an_app_s_frame_as_it_was() {
    let mut app = started_app(|_: &Values| whole_bar(), WINDOW, 1.0);
    let before = app.draw_frame(frame_at(0));
    let values_before = live_values();

    let mut views = still(narrow_bar);
    views.show_held("b button");
    let _ = drawn_by(&mut views);
    drop(views);

    assert_eq!(live_values(), values_before);
    assert_eq!(
        app.draw_frame(frame_at(0)).display_list,
        before.display_list
    );
}
