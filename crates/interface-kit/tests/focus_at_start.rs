use host_contract::{Haptics, Key, KeyEvent, NamedKey};
use interface_kit::{
    ControlDescription, ControlDescriptions, ControlId, ControlState, ControlStates, Role, View,
    button, column, shown_when,
};

use crate::view_tree::logged_app::{
    BUTTON, Log, Logged, Values, focused, letter, log_view, logged, press_control_tab, press_key,
    started, tab,
};
use crate::view_tree::{rect, sized};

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
