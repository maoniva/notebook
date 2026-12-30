use drawing::{Colour, DisplayList};
use geometry::{Insets, Point, Rect, Scale, Size};
use host_contract::{App, AppArea, Frame, HostTime, ScrollerName};
use interface_kit::{
    BarSegment, MenuEvents, MenuShown, StillViews, Theme, View, bar_segmented_control, column, menu,
};
use reactive_values::{Reactive, derived, live_values};

use crate::bar_views::{fills_in, four_buttons_with_a_divider_among_them, worded};
use crate::bar_views_scrolled::{NARROW_BAR, narrow_bar_of};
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
        sheet: None,
    }
}

fn fills_drawn_by(views: &mut StillViews<Action>, colour: Colour) -> Vec<Rect> {
    fills_in(&drawn_by(views), colour)
}

#[test]
fn a_still_bar_draws_its_glass_and_its_button_shown_on() {
    let mut views = still(whole_bar);

    assert_eq!(
        fills_drawn_by(&mut views, Theme::LIGHT.row_fill),
        vec![rect(100.0, 50.0, 156.0, 36.0)]
    );
    assert_eq!(
        fills_drawn_by(&mut views, Theme::LIGHT.on_fill),
        vec![rect(133.0, 55.0, 26.0, 26.0)]
    );
}

fn bar_with_its_second_segment_chosen() -> View<Action> {
    let segment = |name, action| BarSegment {
        name,
        content: worded(name),
        action,
    };
    interface_kit::bar(
        Theme::LIGHT,
        Point::new(100.0, 50.0),
        u8::MAX,
        vec![bar_segmented_control(
            Theme::LIGHT,
            Reactive::new("chosen", Some(1)),
            0,
            vec![
                segment("one", Action::PressedOuter),
                segment("two", Action::PressedInner),
            ],
        )],
    )
}

#[test]
fn a_still_segmented_control_draws_its_raised_fill_in_place_with_no_app_on_the_thread() {
    let mut views = still(bar_with_its_second_segment_chosen);

    assert_eq!(
        fills_drawn_by(&mut views, Theme::LIGHT.segment_on_fill),
        vec![rect(140.0, 58.0, 26.0, 20.0)]
    );
}

#[test]
fn a_still_view_shown_held_draws_so_without_a_pointer() {
    let mut views = still(whole_bar);
    let untouched = fills_drawn_by(&mut views, Theme::LIGHT.held_fill);

    assert!(views.show_held("u button"));

    assert_eq!(untouched, Vec::new());
    assert_eq!(
        fills_drawn_by(&mut views, Theme::LIGHT.held_fill),
        vec![rect(170.0, 55.0, 26.0, 26.0)]
    );
}

#[test]
fn a_still_bar_is_drawn_scrolled_as_far_as_it_is_asked_and_no_further_than_its_end() {
    let mut views = still(narrow_bar);
    let on_fills = [20.0, 4.0, 10_000.0, 0.0].map(|offset| {
        assert!(views.scroll_to(NARROW_BAR, offset));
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
fn dropped_still_views_leave_no_values_behind() {
    let mut views = still(narrow_bar);
    let _ = drawn_by(&mut views);
    drop(views);

    assert_eq!(live_values(), 0);
}

#[test]
fn still_views_leave_an_app_s_frame_as_it_was() {
    let mut app = started_app(|_: &Values| whole_bar(), WINDOW, 1.0);
    app.draw_frame(frame_at(0));

    let mut views = still(whole_bar);
    let found = views.show_held("b button");
    let _ = drawn_by(&mut views);
    drop(views);
    let frame = app.draw_frame(frame_at(0));

    assert!(found);
    assert_eq!(app.drawn_again(), Vec::<String>::new());
    assert_eq!(fills_in(&frame, Theme::LIGHT.held_fill), Vec::new());
}

#[test]
fn still_views_say_whether_they_hold_the_view_they_are_asked_to_show() {
    let views = still(narrow_bar);

    assert!(views.show_held("b button"));
    assert!(views.scroll_to(NARROW_BAR, 4.0));
    assert!(!views.show_held("no such view"));
    assert!(!views.show_held("bar divider"));
    assert!(!views.scroll_to(ScrollerName("no such scroller"), 4.0));
}

#[test]
#[should_panic(expected = "picks its version only as the one view of an overlay")]
fn a_menu_opened_where_no_host_says_what_it_can_show_fails() {
    let _ = still(|| {
        column(()).overlay(true, "menu", (), |()| {
            menu(
                derived("menu shown", MenuShown::<u32>::empty),
                MenuEvents {
                    chosen: |_| Action::PressedInner,
                    closed: || Action::HideInner,
                },
            )
        })
    });
}
