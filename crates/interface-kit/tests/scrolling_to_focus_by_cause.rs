use geometry::{Point, Rect, Vector};
use host_contract::{
    App, Haptics, HostEventKind, HostRequest, Key, Modifiers, NamedKey, PointerPhase, ScrollDelta,
    ScrollEvent, ScrollPhase, ScrollerMotion, ScrollerName,
};
use interface_kit::{
    FocusCause, FocusRequest, OverlayOfViews, Style, View, column, leaf, shown_when,
};

use crate::scrolled_views::wheel_lines_at;
use crate::scrolling_to_focus::{
    TestApp, button_named, control_named, room, scrolled_down, two_buttons_beside_follower,
};
use crate::support::{NoProps, click, finger_event_of, mouse, mouse_at};
use crate::view_tree::logged_app::{
    Logged, Values, focused, letter, place_of, press_key, started, tab,
};
use crate::view_tree::{at, frame_at, rect};
use crate::views_follower::{
    ViewsFollower, ask_for_focus, give_follower_a_focus_request,
    give_follower_a_focus_request_once_told_of,
};

const LAST_OUT_OF_SIGHT: Rect = rect(0.0, 100.0, 60.0, 0.0);
const LAST_SCROLLED_TO: Rect = rect(0.0, 80.0, 60.0, 20.0);

const fn focus_by_the_app_on(name: &'static str) -> FocusRequest {
    FocusRequest::MoveTo {
        control: control_named(name),
        cause: FocusCause::App,
    }
}

fn place_of_last_two_frames_later(app: &mut TestApp, millis: u64) -> Rect {
    app.draw_frame(frame_at(millis));
    app.draw_frame(frame_at(millis + 10));
    assert_eq!(focused(app), [control_named("last")]);
    place_of(app, control_named("last"))
}

#[test]
fn a_scroll_or_a_pointer_event_that_moves_the_focus_scrolls_nothing_to_it() {
    let moves_of_the_focus = [
        wheel_lines_at(1.0, 300.0, 250.0),
        HostEventKind::ScrollerMoved {
            scroller: ScrollerName("another"),
            scroller_offset: 10.0,
            motion: ScrollerMotion::Settled,
        },
        HostEventKind::Pointer(mouse(PointerPhase::Down, 300.0, 250.0)),
        HostEventKind::Pointer(mouse(PointerPhase::Move, 300.0, 250.0)),
    ];
    for event in moves_of_the_focus {
        let mut app = started(two_buttons_beside_follower, Haptics::NotPlayed);
        give_follower_a_focus_request(focus_by_the_app_on("last"));
        app.handle_event(at(10, event));

        assert_eq!(
            place_of_last_two_frames_later(&mut app, 20),
            LAST_OUT_OF_SIGHT
        );
    }
}

#[test]
fn a_request_first_taken_in_a_frame_scrolls_within_that_frame() {
    let mut app = started(two_buttons_beside_follower, Haptics::NotPlayed);
    give_follower_a_focus_request(focus_by_the_app_on("last"));
    app.draw_frame(frame_at(10));

    assert_eq!(place_of(&app, control_named("last")), LAST_SCROLLED_TO);
}

fn finger_event_at(phase: PointerPhase, y: f32) -> HostEventKind {
    HostEventKind::Pointer(finger_event_of(1, phase, 30.0, y))
}

const fn trackpad_fingers(phase: ScrollPhase, pixels: f32) -> HostEventKind {
    HostEventKind::Scroll(ScrollEvent {
        delta: ScrollDelta::Pixels(Vector::new(0.0, pixels)),
        phase,
        position: Point::new(30.0, 60.0),
        modifiers: Modifiers::NONE,
    })
}

#[test]
fn a_key_s_scroll_to_a_control_waits_while_a_finger_drags_the_scroll_view_and_goes_on_once_it_lets_go()
 {
    let drags = [
        (
            vec![
                trackpad_fingers(ScrollPhase::FingerStart, 0.0),
                trackpad_fingers(ScrollPhase::FingerMove, 1.0),
            ],
            trackpad_fingers(ScrollPhase::FingerEnd, 0.0),
        ),
        (
            vec![
                finger_event_at(PointerPhase::Down, 60.0),
                finger_event_at(PointerPhase::Move, 72.0),
            ],
            finger_event_at(PointerPhase::Up, 72.0),
        ),
        (
            vec![
                finger_event_at(PointerPhase::Down, 60.0),
                finger_event_at(PointerPhase::Move, 72.0),
            ],
            finger_event_at(PointerPhase::Cancel, 72.0),
        ),
    ];
    for (held, let_go) in drags {
        let mut app = started(two_buttons_beside_follower, Haptics::NotPlayed);
        press_key(&mut app, 10, tab());
        for event in held {
            app.handle_event(at(20, event));
        }
        press_key(&mut app, 30, tab());
        app.draw_frame(frame_at(40));
        let while_held = place_of(&app, control_named("last"));
        app.drain_requests(&mut Vec::new());
        app.handle_event(at(500, let_go.clone()));
        let mut asked_for = Vec::new();
        app.drain_requests(&mut asked_for);

        assert_eq!(while_held.size.height, 0.0, "{let_go:?}");
        assert_eq!(asked_for, [HostRequest::Frame], "{let_go:?}");
        assert_eq!(
            place_of_last_two_frames_later(&mut app, 510),
            LAST_SCROLLED_TO,
            "{let_go:?}"
        );
    }
}

fn last_button_below(_: NoProps) -> View<Logged> {
    column((room(130.0), button_named("last")))
}

fn button_that_shows_the_last_beside_follower(values: &Values) -> View<Logged> {
    column((
        scrolled_down(
            "outer",
            100.0,
            column((
                button_named("show the last"),
                shown_when(
                    values.log.map(|log| !log.is_empty()),
                    "below",
                    NoProps,
                    last_button_below,
                ),
            )),
        ),
        leaf("views follower", ViewsFollower),
    ))
}

#[test]
fn a_press_scrolls_nothing_to_a_control_it_shows_and_the_app_focuses_for_it() {
    let mut app = started(
        button_that_shows_the_last_beside_follower,
        Haptics::NotPlayed,
    );
    give_follower_a_focus_request(focus_by_the_app_on("last"));
    mouse_at(&mut app, 10, PointerPhase::Down, 30.0, 10.0);

    assert_eq!(
        place_of_last_two_frames_later(&mut app, 20),
        LAST_OUT_OF_SIGHT
    );
}

#[test]
fn a_request_a_follower_makes_on_being_told_of_a_move_a_press_made_scrolls_nothing() {
    let mut app = started(
        button_that_shows_the_last_beside_follower,
        Haptics::NotPlayed,
    );
    give_follower_a_focus_request(focus_by_the_app_on("last"));
    give_follower_a_focus_request_once_told_of(
        control_named("last"),
        focus_by_the_app_on("show the last"),
    );
    give_follower_a_focus_request_once_told_of(
        control_named("show the last"),
        focus_by_the_app_on("last"),
    );
    mouse_at(&mut app, 10, PointerPhase::Down, 30.0, 10.0);

    assert_eq!(
        place_of_last_two_frames_later(&mut app, 20),
        LAST_OUT_OF_SIGHT
    );
}

#[test]
fn a_key_scrolls_to_a_control_it_shows_though_the_pointer_moves_before_the_next_frame() {
    let mut app = started(
        button_that_shows_the_last_beside_follower,
        Haptics::NotPlayed,
    );
    press_key(&mut app, 10, tab());
    give_follower_a_focus_request(focus_by_the_app_on("last"));
    press_key(&mut app, 20, Key::Named(NamedKey::Enter));
    let in_the_event = place_of(&app, control_named("last"));
    mouse_at(&mut app, 21, PointerPhase::Move, 300.0, 250.0);

    assert_eq!(in_the_event, LAST_SCROLLED_TO);
    assert_eq!(
        place_of_last_two_frames_later(&mut app, 30),
        LAST_SCROLLED_TO
    );
}

#[test]
fn a_focus_asked_for_in_one_event_and_moved_in_a_later_one_scrolls_as_the_first_says() {
    let mut asked_by_the_pointer = started(
        button_that_shows_the_last_beside_follower,
        Haptics::NotPlayed,
    );
    give_follower_a_focus_request(focus_by_the_app_on("last"));
    mouse_at(
        &mut asked_by_the_pointer,
        10,
        PointerPhase::Move,
        300.0,
        250.0,
    );
    press_key(&mut asked_by_the_pointer, 11, letter("n"));

    let mut asked_by_the_app = started(
        button_that_shows_the_last_beside_follower,
        Haptics::NotPlayed,
    );
    ask_for_focus(&mut asked_by_the_app, 10, focus_by_the_app_on("last"));
    mouse_at(&mut asked_by_the_app, 11, PointerPhase::Down, 30.0, 10.0);

    assert_eq!(
        place_of_last_two_frames_later(&mut asked_by_the_pointer, 20),
        LAST_OUT_OF_SIGHT
    );
    assert_eq!(
        place_of_last_two_frames_later(&mut asked_by_the_app, 20),
        LAST_SCROLLED_TO
    );
}

fn overlay_with_the_focus_below(_: NoProps) -> View<Logged> {
    column((scrolled_down(
        "in the overlay",
        100.0,
        column((room(150.0), button_named("last").focused_at_start())),
    ),))
    .style(Style::WHOLE_AREA)
}

fn opener_of_overlay_with_the_focus_below(values: &Values) -> View<Logged> {
    column((button_named("open").overlay_of_views(
        values.log.map(|log| !log.is_empty()),
        "overlay",
        NoProps,
        OverlayOfViews {
            set_up: overlay_with_the_focus_below,
            close: Logged::Pressed("shut"),
        },
    ),))
}

#[test]
fn an_overlay_scrolls_to_its_control_focused_at_start_when_a_key_opens_it_and_not_when_a_press_does()
 {
    let mut by_a_press = started(opener_of_overlay_with_the_focus_below, Haptics::NotPlayed);
    click(&mut by_a_press, 10, 30.0, 10.0);
    let mut by_a_key = started(opener_of_overlay_with_the_focus_below, Haptics::NotPlayed);
    press_key(&mut by_a_key, 10, tab());
    press_key(&mut by_a_key, 20, Key::Named(NamedKey::Enter));

    assert_eq!(
        place_of_last_two_frames_later(&mut by_a_press, 30),
        LAST_OUT_OF_SIGHT
    );
    assert_eq!(
        place_of_last_two_frames_later(&mut by_a_key, 30),
        LAST_SCROLLED_TO
    );
}
