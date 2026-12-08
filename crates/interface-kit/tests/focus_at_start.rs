use host_contract::{App, Haptics, HostEventKind, Key, KeyEvent, NamedKey, PointerPhase};
use interface_kit::{
    ControlDescription, ControlDescriptions, ControlId, ControlState, ControlStates, Role,
    TextFieldEvents, TextFieldLook, TextFieldShape, View, button, column, shown_when, text_field,
};

use crate::support::mouse;

use crate::view_tree::logged_app::{
    BUTTON, Log, Logged, Values, focused, letter, log_view, logged, press_control_tab, press_key,
    started, tab,
};
use crate::view_tree::{at, rect, sized};

fn typed(key: &KeyEvent) -> Option<Logged> {
    matches!(key.key, Key::Character(_)).then_some(Logged::Key("typed"))
}

#[derive(Clone, Copy)]
struct NoProps;

fn text_area(_: NoProps) -> View<Logged> {
    column(())
        .named("text area")
        .style(sized(200.0, 100.0))
        .describe(Role::TextArea, "Notes")
        .on_key(typed)
        .focused_at_start()
}

fn press_button(_: NoProps) -> View<Logged> {
    button("Press")
        .named("button")
        .style(BUTTON)
        .describe(Role::Button, "Press")
        .on_press(Logged::Pressed("button"))
}

const fn log_is_empty(log: &Log) -> bool {
    log.is_empty()
}

fn text_area_disabled_while_one_thing_is_logged(log: &Log) -> ControlDescriptions {
    let mut descriptions = ControlDescriptions::default();
    descriptions.push(ControlDescription {
        id: ControlId::new("text area", 0),
        parent: None,
        role: Role::TextArea,
        label: "Notes".to_owned(),
        value: None,
        rect: rect(0.0, 20.0, 200.0, 100.0),
        states: ControlStates::NONE.with_if(ControlState::Disabled, log.len() == 1),
        place_in_set: None,
        problem: None,
    });
    descriptions
}

fn typed_described(_: &ControlDescription, key: &KeyEvent) -> Option<Logged> {
    typed(key)
}

const fn log_has_something(log: &Log) -> bool {
    !log.is_empty()
}

fn text_area_once_something_is_logged(values: &Values) -> View<Logged> {
    shown_when(
        values.log.map(log_has_something),
        "late text area",
        NoProps,
        text_area,
    )
}

fn text_area_described_late(values: &Values) -> View<Logged> {
    column((
        press_button(NoProps),
        text_area_once_something_is_logged(values),
        log_view(values),
    ))
    .named("root")
}

fn search_field() -> View<Logged> {
    text_field(
        "search field",
        "Search",
        TextFieldLook {
            shape: TextFieldShape::Rounded,
            leading: None,
            placeholder: "Search".to_owned(),
        },
        TextFieldEvents {
            edited: |_| Logged::Key("edited"),
            finished: |_| Logged::Key("finished"),
        },
    )
    .style(sized(120.0, 28.0))
}

fn text_area_described_late_after_a_search_field(values: &Values) -> View<Logged> {
    column((
        search_field(),
        text_area_once_something_is_logged(values),
        log_view(values),
    ))
    .named("root")
}

fn vanishing_button(values: &Values) -> View<Logged> {
    shown_when(
        values.log.map(log_is_empty),
        "vanishing button",
        NoProps,
        press_button,
    )
}

fn text_area_focused_at_start(values: &Values) -> View<Logged> {
    column((
        vanishing_button(values),
        text_area(NoProps),
        log_view(values),
    ))
    .named("root")
}

fn text_area_disabled_for_a_while(values: &Values) -> View<Logged> {
    column((
        vanishing_button(values),
        column(())
            .named("text area")
            .style(sized(200.0, 100.0))
            .describe_from(values.log.map(text_area_disabled_while_one_thing_is_logged))
            .on_described_key(typed_described)
            .focused_at_start(),
        log_view(values),
    ))
    .named("root")
}

fn nothing_focused_at_start(values: &Values) -> View<Logged> {
    column((
        press_button(NoProps),
        column(())
            .named("text area")
            .style(sized(200.0, 100.0))
            .describe(Role::TextArea, "Notes")
            .on_key(typed),
        log_view(values),
    ))
    .named("root")
}

#[test]
fn escape_on_a_button_gives_the_focus_back_to_the_text_area_focused_at_start() {
    let mut app = started(text_area_focused_at_start, Haptics::NotPlayed);
    press_control_tab(&mut app, 10);
    let on_button = focused(&app);

    press_key(&mut app, 20, Key::Named(NamedKey::Escape));
    let after_escape = focused(&app);
    press_key(&mut app, 30, letter("x"));

    assert_eq!(on_button, [ControlId::new("button", 0)]);
    assert_eq!(after_escape, [ControlId::new("text area", 0)]);
    assert_eq!(logged(&app), "Key(\"typed\")");
}

#[test]
fn a_focused_button_that_vanishes_gives_the_focus_to_the_text_area_focused_at_start() {
    let mut app = started(text_area_focused_at_start, Haptics::NotPlayed);
    press_control_tab(&mut app, 10);
    press_key(&mut app, 20, Key::Named(NamedKey::Enter));

    press_key(&mut app, 30, letter("x"));

    assert_eq!(focused(&app), [ControlId::new("text area", 0)]);
    assert_eq!(logged(&app), "Pressed(\"button\"), Key(\"typed\")");
}

#[test]
fn a_focused_button_that_vanishes_while_the_control_focused_at_start_is_disabled_gives_the_focus_to_the_main_control()
 {
    let mut app = started(text_area_disabled_for_a_while, Haptics::NotPlayed);
    press_control_tab(&mut app, 10);
    press_key(&mut app, 20, Key::Named(NamedKey::Enter));

    press_key(&mut app, 30, letter("x"));

    assert_eq!(focused(&app), []);
    assert_eq!(logged(&app), "Pressed(\"button\")");
}

#[test]
fn escape_on_the_main_control_gives_the_focus_back_to_the_control_focused_at_start_once_it_is_enabled()
 {
    let mut app = started(text_area_disabled_for_a_while, Haptics::NotPlayed);
    press_control_tab(&mut app, 10);
    press_key(&mut app, 20, Key::Named(NamedKey::Enter));
    press_key(&mut app, 30, letter("n"));
    let on_main_control = focused(&app);

    press_key(&mut app, 40, Key::Named(NamedKey::Escape));
    let after_escape = focused(&app);
    press_key(&mut app, 50, letter("x"));

    assert_eq!(on_main_control, []);
    assert_eq!(after_escape, [ControlId::new("text area", 0)]);
    assert_eq!(logged(&app), "Pressed(\"button\"), App, Key(\"typed\")");
}

#[test]
fn escape_on_a_button_gives_the_focus_back_to_the_main_control_when_no_view_is_focused_at_start() {
    let mut app = started(nothing_focused_at_start, Haptics::NotPlayed);
    press_key(&mut app, 10, tab());
    let on_button = focused(&app);

    press_key(&mut app, 20, Key::Named(NamedKey::Escape));
    press_key(&mut app, 30, letter("x"));

    assert_eq!(on_button, [ControlId::new("button", 0)]);
    assert_eq!(focused(&app), []);
    assert_eq!(logged(&app), "nothing");
}

#[test]
fn the_focus_starts_on_a_control_focused_at_start_once_an_event_describes_it() {
    let mut app = started(text_area_described_late, Haptics::NotPlayed);
    let at_start = focused(&app);

    press_key(&mut app, 10, letter("n"));
    let after_described = focused(&app);
    press_key(&mut app, 20, letter("x"));

    assert_eq!(at_start, []);
    assert_eq!(after_described, [ControlId::new("text area", 0)]);
    assert_eq!(logged(&app), "App, Key(\"typed\")");
}

#[test]
fn a_control_focused_at_start_described_after_a_key_moved_the_focus_leaves_the_focus_there() {
    let mut app = started(text_area_described_late, Haptics::NotPlayed);
    press_key(&mut app, 10, tab());

    press_key(&mut app, 20, Key::Named(NamedKey::Enter));

    assert_eq!(focused(&app), [ControlId::new("button", 0)]);
    assert_eq!(logged(&app), "Pressed(\"button\")");
}

#[test]
fn a_control_focused_at_start_described_after_a_press_moved_the_focus_leaves_the_focus_there() {
    let mut app = started(
        text_area_described_late_after_a_search_field,
        Haptics::NotPlayed,
    );
    app.handle_event(at(
        10,
        HostEventKind::Pointer(mouse(PointerPhase::Down, 10.0, 10.0)),
    ));
    app.handle_event(at(
        20,
        HostEventKind::Pointer(mouse(PointerPhase::Up, 10.0, 10.0)),
    ));

    press_key(&mut app, 30, Key::Named(NamedKey::Enter));

    assert_eq!(focused(&app), [ControlId::new("search field", 0)]);
    assert_eq!(logged(&app), "Key(\"finished\")");
}

#[test]
fn escape_gives_the_focus_back_to_a_control_focused_at_start_that_an_event_described_late() {
    let mut app = started(text_area_described_late, Haptics::NotPlayed);
    press_key(&mut app, 10, letter("n"));
    press_control_tab(&mut app, 20);
    let on_button = focused(&app);

    press_key(&mut app, 30, Key::Named(NamedKey::Escape));
    let after_escape = focused(&app);
    press_key(&mut app, 40, letter("x"));

    assert_eq!(on_button, [ControlId::new("button", 0)]);
    assert_eq!(after_escape, [ControlId::new("text area", 0)]);
    assert_eq!(logged(&app), "App, Key(\"typed\")");
}
