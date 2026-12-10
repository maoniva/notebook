use host_contract::{EventOutcome, Haptics, Key, NamedKey};
use interface_kit::{Role, View, button, column, opens_menu};

use crate::view_tree::logged_app::{
    BUTTON, Logged, Values, letter, log_view, logged, press_key, started, tab,
};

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
