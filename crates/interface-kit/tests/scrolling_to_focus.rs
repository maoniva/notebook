use geometry::{Point, Rect};
use host_contract::{
    App, Haptics, HostEventKind, Key, NamedKey, PointerPhase, ScrollAxis, ScrollBar,
    ScrollerMotion, ScrollerName,
};
use interface_kit::{
    ControlId, ControlSizes, Direction, FocusCause, FocusRequest, KitApp, Length, ListLook,
    ListRows, OverlayOfViews, Placing, Role, ScrollViewOptions, Style, TextFieldEvents,
    TextFieldLook, TextFieldShape, View, column, leaf, list, row, scroll_view, shown_when,
    text_field,
};
use reactive_values::Reactive;

use crate::scrolled_views::wheel_lines_at;
use crate::support::{NoProps, WHOLE_AREA, click, mouse, mouse_at};
use crate::view_tree::logged_app::{
    BUTTON, Logged, Model, Values, described_button, focused, letter, place_of, press_key, started,
    tab,
};
use crate::view_tree::{at, frame_at, rect, sized};
use crate::views_follower::{ViewsFollower, ask_for_focus, give_follower_a_focus_request};

type TestApp = KitApp<Model, Values, Logged>;

const fn scrolling(name: &'static str, axis: ScrollAxis) -> ScrollViewOptions {
    ScrollViewOptions {
        scroller: ScrollerName(name),
        axis,
        scroll_bar: ScrollBar::Shown,
        line_length: 10.0,
    }
}

fn scrolled_down(name: &'static str, height: f32, content: View<Logged>) -> View<Logged> {
    scroll_view(scrolling(name, ScrollAxis::Vertical), content)
        .named(name)
        .style(Style {
            shrink: 0.0,
            ..sized(100.0, height)
        })
}

fn button_named(name: &'static str) -> View<Logged> {
    described_button(name, name, BUTTON)
}

fn room(height: f32) -> View<Logged> {
    column(()).style(Style {
        shrink: 0.0,
        ..sized(10.0, height)
    })
}

const fn control_named(name: &'static str) -> ControlId {
    ControlId::new(name, 0)
}

fn press_and_find(app: &mut TestApp, millis: u64, key: Key) -> (&'static str, Rect) {
    press_key(app, millis, key);
    let control = focused(app)[0].control;
    let in_the_event = place_of(app, control_named(control));
    app.draw_frame(frame_at(millis + 1));
    assert_eq!(place_of(app, control_named(control)), in_the_event);
    (control, in_the_event)
}

fn a_scroll_view_inside_another(_: &Values) -> View<Logged> {
    column((scrolled_down(
        "outer",
        100.0,
        column((
            room(10.0),
            button_named("above"),
            room(170.0),
            scrolled_down(
                "inner",
                60.0,
                column((
                    button_named("inner first"),
                    room(100.0),
                    button_named("inner last"),
                )),
            ),
            room(100.0),
        )),
    ),))
}

#[test]
fn each_scroll_view_around_a_control_scrolls_as_far_as_it_needs_to_show_it() {
    let mut app = started(a_scroll_view_inside_another, Haptics::NotPlayed);

    let visited: Vec<_> = [10, 20, 30, 40]
        .map(|millis| press_and_find(&mut app, millis, tab()))
        .into();

    assert_eq!(
        visited,
        [
            ("above", rect(0.0, 10.0, 60.0, 20.0)),
            ("inner first", rect(0.0, 80.0, 60.0, 20.0)),
            ("inner last", rect(0.0, 80.0, 60.0, 20.0)),
            ("above", rect(0.0, 10.0, 60.0, 20.0)),
        ]
    );
}

fn a_button_taller_than_its_scroll_view(_: &Values) -> View<Logged> {
    column((scrolled_down(
        "outer",
        100.0,
        column((
            button_named("above"),
            room(30.0),
            described_button("tall", "tall", sized(60.0, 150.0)),
            room(100.0),
        )),
    ),))
}

#[test]
fn a_control_taller_than_its_scroll_view_shows_from_its_start() {
    let mut app = started(a_button_taller_than_its_scroll_view, Haptics::NotPlayed);
    press_key(&mut app, 10, tab());

    assert_eq!(
        press_and_find(&mut app, 20, tab()),
        ("tall", rect(0.0, 0.0, 60.0, 100.0))
    );
}

fn a_button_of_part_of_a_pixel(_: &Values) -> View<Logged> {
    column((scrolled_down(
        "outer",
        100.0,
        column((
            room(150.25),
            described_button("almost as tall", "almost as tall", sized(60.0, 99.5)),
            room(100.0),
        )),
    ),))
}

#[test]
fn a_scroll_view_moves_by_whole_pixels_and_settles_on_a_control_almost_as_tall() {
    let mut app = started(a_button_of_part_of_a_pixel, Haptics::NotPlayed);

    assert_eq!(
        press_and_find(&mut app, 10, tab()),
        ("almost as tall", rect(0.0, 0.0, 60.0, 99.5))
    );
}

fn field_cut_in_part(_: &Values) -> View<Logged> {
    column((scrolled_down(
        "outer",
        100.0,
        column((
            button_named("above"),
            room(70.0),
            text_field(
                "word",
                "Word",
                TextFieldLook {
                    shape: TextFieldShape::Rounded,
                    leading: None,
                    placeholder: String::new(),
                },
                TextFieldEvents {
                    edited: |_| Logged::App,
                    finished: |_| Logged::App,
                },
            )
            .style(sized(60.0, 28.0)),
            room(100.0),
        )),
    ),))
}

#[test]
fn a_press_on_a_control_cut_in_part_scrolls_nothing_and_a_key_shows_it_whole() {
    let mut app = started(field_cut_in_part, Haptics::NotPlayed);

    click(&mut app, 10, 30.0, 95.0);
    app.draw_frame(frame_at(20));
    assert_eq!(focused(&app), [control_named("word")]);
    assert_eq!(
        place_of(&app, control_named("word")),
        rect(0.0, 90.0, 60.0, 10.0)
    );

    press_key(&mut app, 30, tab());
    assert_eq!(
        press_and_find(&mut app, 40, tab()),
        ("word", rect(0.0, 72.0, 60.0, 28.0))
    );
}

fn one_button_below(_: &Values) -> View<Logged> {
    column((scrolled_down(
        "outer",
        100.0,
        column((room(20.0), button_named("only"), room(200.0))),
    ),))
}

#[test]
fn tab_shows_the_only_stop_again_once_the_wheel_scrolled_it_away() {
    let mut app = started(one_button_below, Haptics::NotPlayed);
    press_key(&mut app, 10, tab());
    app.handle_event(at(20, wheel_lines_at(10.0, 50.0, 50.0)));
    app.draw_frame(frame_at(30));
    assert_eq!(
        place_of(&app, control_named("only")),
        rect(0.0, 0.0, 60.0, 0.0)
    );

    assert_eq!(
        press_and_find(&mut app, 40, tab()),
        ("only", rect(0.0, 20.0, 60.0, 20.0))
    );
}

fn a_group_scrolled_sideways(_: &Values) -> View<Logged> {
    column((scroll_view(
        scrolling("sideways", ScrollAxis::Horizontal),
        row((
            button_named("one"),
            button_named("two"),
            button_named("three"),
        )),
    )
    .named("group")
    .describe(Role::Group, "Group")
    .style(Style {
        direction: Direction::Row,
        ..sized(100.0, 20.0)
    }),))
}

#[test]
fn the_arrow_keys_scroll_a_group_sideways_to_the_button_they_reach() {
    let mut app = started(a_group_scrolled_sideways, Haptics::NotPlayed);
    press_key(&mut app, 10, tab());

    let right = || Key::Named(NamedKey::ArrowRight);
    let visited: Vec<_> = [20, 30, 40]
        .map(|millis| press_and_find(&mut app, millis, right()))
        .into();

    assert_eq!(
        visited,
        [
            ("one", rect(0.0, 0.0, 60.0, 20.0)),
            ("two", rect(40.0, 0.0, 60.0, 20.0)),
            ("three", rect(40.0, 0.0, 60.0, 20.0)),
        ]
    );
}

fn buttons_no_scroll_brings_into_sight(_: &Values) -> View<Logged> {
    column((
        button_named("in sight"),
        scrolled_down(
            "outer",
            100.0,
            row((
                room(10.0).style(Style {
                    width: Length::Fixed(110.0),
                    shrink: 0.0,
                    ..Style::COLUMN
                }),
                button_named("beside it"),
            )),
        ),
        scrolled_down("none of it shows", 0.0, button_named("in no room")),
    ))
}

#[test]
fn a_control_no_scroll_brings_into_sight_is_no_stop() {
    let mut app = started(buttons_no_scroll_brings_into_sight, Haptics::NotPlayed);

    let visited = [10, 20].map(|millis| press_and_find(&mut app, millis, tab()).0);

    assert_eq!(visited, ["in sight", "in sight"]);
}

fn overlay_with_the_focus(_: NoProps) -> View<Logged> {
    column((button_named("shut")
        .style(Style {
            placing: Placing::At(Point::new(200.0, 200.0)),
            ..BUTTON
        })
        .focused_at_start(),))
    .style(WHOLE_AREA)
}

fn opener_cut_in_part(values: &Values) -> View<Logged> {
    column((scrolled_down(
        "outer",
        100.0,
        column((
            room(90.0),
            button_named("open").overlay_of_views(
                values.log.map(|log| log.len() % 2 == 1),
                "overlay",
                NoProps,
                OverlayOfViews {
                    set_up: overlay_with_the_focus,
                    close: Logged::Pressed("shut"),
                },
            ),
            room(100.0),
        )),
    ),))
}

fn place_of_opener_once_shut(shut: impl FnOnce(&mut TestApp)) -> Rect {
    let mut app = started(opener_cut_in_part, Haptics::NotPlayed);
    click(&mut app, 10, 30.0, 95.0);
    app.draw_frame(frame_at(20));
    assert_eq!(focused(&app), [control_named("shut")]);
    shut(&mut app);
    app.draw_frame(frame_at(40));
    press_key(&mut app, 50, Key::Named(NamedKey::ArrowDown));
    app.draw_frame(frame_at(60));
    assert_eq!(focused(&app), [control_named("open")]);
    place_of(&app, control_named("open"))
}

#[test]
fn a_press_that_shuts_an_overlay_scrolls_nothing_to_its_opener_and_escape_shows_it_whole() {
    let by_a_press_outside = place_of_opener_once_shut(|app| click(app, 30, 300.0, 50.0));
    let by_a_press_inside = place_of_opener_once_shut(|app| click(app, 30, 210.0, 210.0));
    let by_escape = place_of_opener_once_shut(|app| {
        press_key(app, 30, Key::Named(NamedKey::Escape));
    });

    assert_eq!(by_a_press_outside, rect(0.0, 90.0, 60.0, 10.0));
    assert_eq!(by_a_press_inside, rect(0.0, 90.0, 60.0, 10.0));
    assert_eq!(by_escape, rect(0.0, 80.0, 60.0, 20.0));
}

fn scroll_view_whose_start_is_cut_off(_: &Values) -> View<Logged> {
    column((column((scrolled_down(
        "outer",
        100.0,
        column((
            room(50.0),
            button_named("in sight"),
            room(100.0),
            button_named("below"),
        )),
    )
    .style(Style {
        placing: Placing::At(Point::new(0.0, -30.0)),
        ..sized(100.0, 100.0)
    }),))
    .style(sized(100.0, 80.0))
    .clips(),))
}

#[test]
fn a_control_in_a_scroll_view_whose_start_another_view_cuts_off_is_a_stop() {
    let mut app = started(scroll_view_whose_start_is_cut_off, Haptics::NotPlayed);

    let visited = [10, 20, 30].map(|millis| press_and_find(&mut app, millis, tab()));

    assert_eq!(
        visited,
        [
            ("in sight", rect(0.0, 20.0, 60.0, 20.0)),
            ("below", rect(0.0, 50.0, 60.0, 20.0)),
            ("in sight", rect(0.0, 20.0, 60.0, 20.0)),
        ]
    );
}

fn scroll_view_whose_end_is_cut_off(_: &Values) -> View<Logged> {
    column((column((scrolled_down(
        "outer",
        100.0,
        column((
            button_named("in sight"),
            room(150.0),
            button_named("below"),
            room(50.0),
        )),
    ),))
    .style(sized(100.0, 80.0))
    .clips(),))
}

#[test]
fn a_control_in_a_scroll_view_whose_end_another_view_cuts_off_is_a_stop_shown_clear_of_the_cut() {
    let mut app = started(scroll_view_whose_end_is_cut_off, Haptics::NotPlayed);

    let visited = [10, 20, 30].map(|millis| press_and_find(&mut app, millis, tab()));

    assert_eq!(
        visited,
        [
            ("in sight", rect(0.0, 0.0, 60.0, 20.0)),
            ("below", rect(0.0, 60.0, 60.0, 20.0)),
            ("in sight", rect(0.0, 0.0, 60.0, 20.0)),
        ]
    );
}

fn a_button_below_focused_at_start(_: &Values) -> View<Logged> {
    column((scrolled_down(
        "outer",
        100.0,
        column((room(150.0), button_named("only").focused_at_start())),
    ),))
}

#[test]
fn a_control_focused_at_start_is_scrolled_to() {
    let app = started(a_button_below_focused_at_start, Haptics::NotPlayed);

    assert_eq!(
        place_of(&app, control_named("only")),
        rect(0.0, 80.0, 60.0, 20.0)
    );
}

fn two_buttons_beside_follower(_: &Values) -> View<Logged> {
    column((
        scrolled_down(
            "outer",
            100.0,
            column((
                room(5.0),
                button_named("first"),
                room(150.0),
                button_named("last"),
            )),
        ),
        leaf("views follower", ViewsFollower),
    ))
}

#[test]
fn a_control_the_app_moves_the_focus_to_is_scrolled_to() {
    let mut app = started(two_buttons_beside_follower, Haptics::NotPlayed);

    ask_for_focus(
        &mut app,
        10,
        FocusRequest::MoveTo {
            control: control_named("last"),
            cause: FocusCause::App,
        },
    );
    app.draw_frame(frame_at(20));

    assert_eq!(
        place_of(&app, control_named("last")),
        rect(0.0, 80.0, 60.0, 20.0)
    );
}

const LAST_OUT_OF_SIGHT: Rect = rect(0.0, 100.0, 60.0, 0.0);
const LAST_SCROLLED_TO: Rect = rect(0.0, 80.0, 60.0, 20.0);

const fn focus_on_last_by_the_app() -> FocusRequest {
    FocusRequest::MoveTo {
        control: control_named("last"),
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
        give_follower_a_focus_request(focus_on_last_by_the_app());
        app.handle_event(at(10, event));

        assert_eq!(
            place_of_last_two_frames_later(&mut app, 20),
            LAST_OUT_OF_SIGHT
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
    give_follower_a_focus_request(focus_on_last_by_the_app());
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
    give_follower_a_focus_request(focus_on_last_by_the_app());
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
    give_follower_a_focus_request(focus_on_last_by_the_app());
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
    ask_for_focus(&mut asked_by_the_app, 10, focus_on_last_by_the_app());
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
    .style(WHOLE_AREA)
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

#[test]
fn a_first_stop_cut_in_part_is_shown_with_the_room_above_it() {
    let mut app = started(two_buttons_beside_follower, Haptics::NotPlayed);
    app.handle_event(at(10, wheel_lines_at(1.0, 50.0, 50.0)));
    app.draw_frame(frame_at(20));
    assert_eq!(
        place_of(&app, control_named("first")),
        rect(0.0, 0.0, 60.0, 15.0)
    );

    assert_eq!(
        press_and_find(&mut app, 30, tab()),
        ("first", rect(0.0, 5.0, 60.0, 20.0))
    );
}

fn row_with_a_button_at_its_foot(_: u64, _: Reactive<u64>, _: NoProps) -> View<Logged> {
    column((
        room(30.0),
        described_button("in row", "in row", sized(60.0, 10.0)),
    ))
}

fn list_of_rows_with_buttons(values: &Values) -> View<Logged> {
    column((list(
        "rows",
        values.log.map(|_| vec![1_u64, 2, 3, 4]),
        ListRows {
            key_of: |key| *key,
            props: NoProps,
            set_up: row_with_a_button_at_its_foot,
            on_press: None,
            on_menu: None,
        },
        ListLook {
            scroller: ScrollerName("rows"),
            room_above: 8.0,
            room_below: 8.0,
            sizes: ControlSizes::MOUSE,
        },
    )
    .style(sized(100.0, 80.0)),))
}

fn place_of_button_tab_reaches_in_a_row(app: &mut TestApp, millis: u64) -> (u64, Rect) {
    press_key(app, millis, tab());
    app.draw_frame(frame_at(millis + 1));
    let part = focused(app)[0].part;
    (part, place_of(app, ControlId::new("in row", part)))
}

#[test]
fn the_buttons_of_the_rows_a_list_mounts_are_stops_shown_clear_of_the_list_s_rooms() {
    let mut app = started(list_of_rows_with_buttons, Haptics::NotPlayed);

    let visited = [10, 20, 30].map(|millis| place_of_button_tab_reaches_in_a_row(&mut app, millis));

    assert_eq!(
        visited,
        [
            (1, rect(8.0, 38.0, 60.0, 10.0)),
            (2, rect(8.0, 62.0, 60.0, 10.0)),
            (1, rect(8.0, 38.0, 60.0, 10.0)),
        ]
    );
}
