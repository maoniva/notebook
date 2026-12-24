use geometry::Rect;
use host_contract::{App, Haptics, Key, NamedKey, ScrollAxis, ScrollBar, ScrollerName};
use interface_kit::{
    ControlId, DescribesControls, Direction, KitApp, Length, Role, ScrollViewOptions, Style,
    TextFieldEvents, TextFieldLook, TextFieldShape, View, column, row, scroll_view, text_field,
};

use crate::scrolled_views::wheel_lines_at;
use crate::support::click;
use crate::view_tree::logged_app::{
    BUTTON, Logged, Model, Values, described_button, focused, press_key, started, tab,
};
use crate::view_tree::{at, frame_at, rect, sized};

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

fn place_of(app: &TestApp, control: &'static str) -> Rect {
    app.control_descriptions()
        .as_slice()
        .iter()
        .find(|description| description.id == ControlId::new(control, 0))
        .expect("the control is described")
        .rect
}

fn press_and_find(app: &mut TestApp, millis: u64, key: Key) -> (&'static str, Rect) {
    press_key(app, millis, key);
    let control = focused(app)[0].control;
    let in_the_event = place_of(app, control);
    app.draw_frame(frame_at(millis + 1));
    assert_eq!(place_of(app, control), in_the_event);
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
    assert_eq!(focused(&app), [ControlId::new("word", 0)]);
    assert_eq!(place_of(&app, "word"), rect(0.0, 90.0, 60.0, 10.0));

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
    assert_eq!(place_of(&app, "only"), rect(0.0, 0.0, 60.0, 0.0));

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
