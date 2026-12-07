use host_contract::{EventOutcome, Haptics, Key, KeyEvent, NamedKey};
use interface_kit::{
    ControlDescription, ControlDescriptions, ControlId, ControlStates, Role, View, button, column,
    opens_menu, presses_button,
};

use crate::view_tree::logged_app::{
    BUTTON, Log, Logged, Values, letter, log_view, logged, press_key, started, tab,
};
use crate::view_tree::{rect, sized};

fn menu_button(values: &Values) -> View<Logged> {
    column((
        button("Menu")
            .named("menu")
            .style(BUTTON)
            .describe(Role::MenuButton, "Menu")
            .on_keys(opens_menu, Logged::Key("menu opened"))
            .on_press(Logged::Pressed("menu")),
        log_view(values),
    ))
}

#[test]
fn a_view_sends_its_action_for_each_key_its_function_names_before_its_press() {
    let mut app = started(menu_button, Haptics::NotPlayed);
    press_key(&mut app, 10, tab());

    let on_down = press_key(&mut app, 20, Key::Named(NamedKey::ArrowDown));
    let on_return = press_key(&mut app, 30, Key::Named(NamedKey::Enter));
    let on_x = press_key(&mut app, 40, letter("x"));

    assert_eq!(
        (on_down, on_return, on_x),
        (
            EventOutcome::Handled,
            EventOutcome::Handled,
            EventOutcome::Ignored
        )
    );
    assert_eq!(logged(&app), "Key(\"menu opened\"), Key(\"menu opened\")");
}

fn described_pair(_: &Log) -> ControlDescriptions {
    let mut descriptions = ControlDescriptions::default();
    for (control, x) in [("first", 0.0), ("second", 60.0)] {
        descriptions.push(ControlDescription {
            id: ControlId::new(control, 0),
            parent: None,
            role: Role::Button,
            label: control.to_owned(),
            value: None,
            rect: rect(x, 0.0, 60.0, 20.0),
            states: ControlStates::NONE,
            place_in_set: None,
            problem: None,
        });
    }
    descriptions
}

fn pressed_described(described: &ControlDescription, key: &KeyEvent) -> Option<Logged> {
    (described.id.control == "second" && presses_button(key))
        .then_some(Logged::Pressed(described.id.control))
}

fn described_buttons(values: &Values) -> View<Logged> {
    column((
        column(())
            .named("described")
            .style(sized(120.0, 20.0))
            .describe_from(values.log.map(described_pair))
            .on_described_key(pressed_described),
        log_view(values),
    ))
}

#[test]
fn a_key_on_a_control_a_view_describes_from_a_property_goes_to_that_view_with_the_control_s_description()
 {
    let mut app = started(described_buttons, Haptics::NotPlayed);
    press_key(&mut app, 10, tab());
    let on_first = press_key(&mut app, 20, Key::Named(NamedKey::Enter));
    press_key(&mut app, 30, tab());

    let on_second = press_key(&mut app, 40, Key::Named(NamedKey::Enter));
    let on_x = press_key(&mut app, 50, letter("x"));

    assert_eq!(
        (on_first, on_second, on_x),
        (
            EventOutcome::Ignored,
            EventOutcome::Handled,
            EventOutcome::Ignored
        )
    );
    assert_eq!(logged(&app), "Pressed(\"second\")");
}
