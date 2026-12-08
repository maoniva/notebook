use host_contract::{
    App, Haptics, HostEventKind, Key, KeyEvent, KeyState, ModifierKey, Modifiers, NamedKey,
};
use interface_kit::{
    ControlId, ControlState, DescribesControls, KitApp, Role, View, button, column, shown_when,
};

use crate::view_tree::logged_app::{
    BUTTON, Log, Logged, Model, Values, letter, log_view, logged, press_key, started, tab,
};
use crate::view_tree::{at, sized};

fn typed(key: &KeyEvent) -> Option<Logged> {
    matches!(key.key, Key::Character(_)).then_some(Logged::Key("typed"))
}

fn text_area() -> View<Logged> {
    column(())
        .named("text area")
        .style(sized(200.0, 100.0))
        .describe(Role::TextArea, "Notes")
        .on_key(typed)
}

#[derive(Clone, Copy)]
struct ButtonProps;

fn vanishing_button(_: ButtonProps) -> View<Logged> {
    button("Press")
        .named("button")
        .style(BUTTON)
        .describe(Role::Button, "Press")
        .on_press(Logged::Pressed("button"))
}

const fn log_is_empty(log: &Log) -> bool {
    log.is_empty()
}

fn text_area_focused_at_start(values: &Values) -> View<Logged> {
    column((
        shown_when(
            values.log.map(log_is_empty),
            "shown button",
            ButtonProps,
            vanishing_button,
        ),
        text_area().focused_at_start(),
        log_view(values),
    ))
    .named("root")
}

fn nothing_focused_at_start(values: &Values) -> View<Logged> {
    column((vanishing_button(ButtonProps), text_area(), log_view(values))).named("root")
}

fn focused(app: &KitApp<Model, Values, Logged>) -> Vec<ControlId> {
    app.control_descriptions()
        .as_slice()
        .iter()
        .filter(|description| description.states.contains(ControlState::Focused))
        .map(|description| description.id)
        .collect()
}

fn control_tab(app: &mut KitApp<Model, Values, Logged>, millis: u64) {
    app.handle_event(at(
        millis,
        HostEventKind::Key(KeyEvent {
            key: tab(),
            state: KeyState::Pressed,
            repeat: false,
            modifiers: Modifiers::NONE.with(ModifierKey::Control),
            text: None,
        }),
    ));
}

#[test]
fn escape_on_a_button_gives_the_focus_back_to_the_text_area_focused_at_start() {
    let mut app = started(text_area_focused_at_start, Haptics::NotPlayed);
    control_tab(&mut app, 10);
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
    control_tab(&mut app, 10);
    press_key(&mut app, 20, Key::Named(NamedKey::Enter));

    press_key(&mut app, 30, letter("x"));

    assert_eq!(focused(&app), [ControlId::new("text area", 0)]);
    assert_eq!(logged(&app), "Pressed(\"button\"), Key(\"typed\")");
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
