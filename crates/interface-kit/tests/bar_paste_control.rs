use drawing::Colour;
use geometry::{Point, Scaling, Size};
use host_contract::{
    App, ClippedPlace, PasteControl, PlatformPasteControl, PointerPhase, ScrollPhase,
};
use interface_kit::{
    BarScroll, PasteControlLook, Theme, View, bar_button, column, paste_control_slot, scrolled_bar,
};
use reactive_values::{Reactive, Readable, derived};

use crate::bar_views::{TestApp, lettered, worded};
use crate::bar_views_scrolled::{column_whose_press_hides_inner, scroll_sideways};
use crate::view_tree::{Action, Values, frame_at, pointer_at, rect, started_app_on, state};

const LOOK: PasteControlLook = PasteControlLook {
    ink: Colour::opaque(1, 2, 3),
    fill: Colour::opaque(250, 251, 252),
    opacity: 200,
    scaling: Scaling::new(Point::new(130.0, 86.0), 0.5),
    takes_presses: true,
};

fn narrow_bar(values: &Values) -> View<Action> {
    let shown = values.inner_shown;
    let look = derived("paste control look", move || shown.get().then_some(LOOK));
    let plain = |name, content| bar_button(name, Theme::LIGHT, content, false, true);
    scrolled_bar(
        Theme::LIGHT,
        Point::new(100.0, 50.0),
        u8::MAX,
        BarScroll {
            scroller: host_contract::ScrollerName("narrow bar"),
            width: 60.0,
            offset_kept_in: None,
            leading_end_jump_count: 0,
        },
        vec![
            plain("b button", lettered("B")),
            plain("i button", lettered("I")).platform_paste_control_over(look),
            plain("select all button", worded("Select All")),
        ],
    )
}

fn bar_in_reach(values: &Values) -> View<Action> {
    column((column_whose_press_hides_inner(), narrow_bar(values)))
}

fn started_with(root: fn(&Values) -> View<Action>, paste_control: PasteControl) -> TestApp {
    let mut host_state = state(Size::new(400.0, 200.0), 1.0);
    host_state.abilities.paste_control = paste_control;
    started_app_on(root, host_state)
}

fn slot_after_scrolling(app: &mut TestApp, millis: u64, pixels: f32) -> Option<ClippedPlace> {
    scroll_sideways(app, millis, ScrollPhase::Wheel, pixels);
    app.draw_frame(frame_at(millis + 1))
        .display_list
        .paste_control_slot()
        .map(|control| control.place)
}

const fn clipped_to_the_bar(left: f32) -> ClippedPlace {
    ClippedPlace {
        rect: rect(left, 55.0, 26.0, 26.0),
        clip: rect(100.0, 50.0, 60.0, 36.0),
        clip_corner_radius: 18.0,
    }
}

#[test]
fn the_platform_s_paste_control_lies_over_its_button_in_its_look_clipped_to_the_bar_s_capsule() {
    let mut app = started_with(bar_in_reach, PasteControl::Platform);

    let frame = app.draw_frame(frame_at(0));

    assert_eq!(
        frame.display_list.paste_control_slot(),
        Some(PlatformPasteControl {
            place: clipped_to_the_bar(133.0),
            ink: Colour::opaque(1, 2, 3),
            fill: Colour::opaque(250, 251, 252),
            opacity: 200,
            scaling: Scaling::new(Point::new(130.0, 86.0), 0.5),
            takes_presses: true,
        })
    );
}

#[test]
fn the_paste_control_follows_its_button_s_scroll_in_the_same_frame_and_goes_once_it_is_out() {
    let mut app = started_with(bar_in_reach, PasteControl::Platform);
    app.draw_frame(frame_at(0));

    assert_eq!(
        slot_after_scrolling(&mut app, 10, 20.0),
        Some(clipped_to_the_bar(113.0))
    );
    assert_eq!(
        slot_after_scrolling(&mut app, 20, 38.0),
        Some(clipped_to_the_bar(75.0))
    );
    assert_eq!(slot_after_scrolling(&mut app, 30, 1.0), None);
    assert_eq!(
        slot_after_scrolling(&mut app, 40, -1.0),
        Some(clipped_to_the_bar(75.0))
    );
}

#[test]
fn a_host_that_draws_no_paste_control_of_its_own_is_given_none() {
    let mut app = started_with(bar_in_reach, PasteControl::Drawn);

    let frame = app.draw_frame(frame_at(0));

    assert_eq!(frame.display_list.paste_control_slot(), None);
}

#[test]
fn the_paste_control_goes_when_its_look_does() {
    let mut app = started_with(bar_in_reach, PasteControl::Platform);
    app.draw_frame(frame_at(0));

    pointer_at(&mut app, 10, PointerPhase::Down, 10.0, 10.0);
    let mut requests = Vec::new();
    app.drain_requests(&mut requests);
    let frame = app.draw_frame(frame_at(20));

    assert!(requests.contains(&host_contract::HostRequest::Frame));
    assert_eq!(frame.display_list.paste_control_slot(), None);
}

fn hidden_bar(values: &Values) -> View<Action> {
    narrow_bar(values).out_of_reach_while(true)
}

#[test]
fn a_hidden_bar_s_paste_control_takes_no_press() {
    let mut app = started_with(hidden_bar, PasteControl::Platform);

    let frame = app.draw_frame(frame_at(0));

    assert_eq!(
        frame
            .display_list
            .paste_control_slot()
            .map(|control| control.takes_presses),
        Some(false)
    );
}

fn hidden_slot(_: &Values) -> View<Action> {
    let control = PlatformPasteControl {
        place: clipped_to_the_bar(133.0),
        ink: LOOK.ink,
        fill: LOOK.fill,
        opacity: LOOK.opacity,
        scaling: LOOK.scaling,
        takes_presses: true,
    };
    paste_control_slot(Reactive::new("paste control", Some(control))).out_of_reach_while(true)
}

#[test]
fn a_hidden_slot_s_paste_control_takes_no_press() {
    let mut app = started_with(hidden_slot, PasteControl::Platform);

    let frame = app.draw_frame(frame_at(0));

    assert_eq!(
        frame
            .display_list
            .paste_control_slot()
            .map(|control| control.takes_presses),
        Some(false)
    );
}

fn bar_after_a_slot_that_places_nothing(values: &Values) -> View<Action> {
    column((
        paste_control_slot(Reactive::new("paste control", None)),
        narrow_bar(values),
    ))
}

#[test]
fn a_slot_that_places_nothing_leaves_the_paste_control_to_the_bar_s_button() {
    let mut app = started_with(bar_after_a_slot_that_places_nothing, PasteControl::Platform);

    let frame = app.draw_frame(frame_at(0));

    assert_eq!(
        frame
            .display_list
            .paste_control_slot()
            .map(|control| control.place),
        Some(clipped_to_the_bar(133.0))
    );
}
