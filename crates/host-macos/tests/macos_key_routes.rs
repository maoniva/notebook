use host_apple::{ScrollerHost, StartingState};
use host_contract::{App, HostEventKind, Key, NamedKey};
use host_macos::parts::{KeyRoute, KeysToApp, Typing, press_key};
use host_macos::{MACOS_ABILITIES, PlatformKey};
use host_test_apps::{ControlsApp, ControlsPage, DocumentApp};
use interface_kit::DescribesControls;

use crate::support::{AT_START, WINDOW, preferences};

const R: PlatformKey<'static> = key(0x0F, "r");
const RETURN: PlatformKey<'static> = key(0x24, "\r");
const LEFT_ARROW: PlatformKey<'static> = key(0x7B, "\u{F702}");
const FULL_STOP: PlatformKey<'static> = key(0x2F, ".");

const fn key(key_code: u16, characters: &'static str) -> PlatformKey<'static> {
    PlatformKey {
        key_code,
        characters,
        characters_ignoring_modifiers: characters,
        modifier_flags: 0,
    }
}

fn host_of<A: App>(app: A) -> ScrollerHost<A> {
    ScrollerHost::new(
        app,
        StartingState {
            view: WINDOW,
            abilities: MACOS_ABILITIES,
            preferences: preferences(),
            gesture_values: host_contract::GestureValues::LEFT_TO_THE_KIT,
            window_focused: true,
        },
        AT_START,
    )
}

fn pressed<A: App>(
    host: &mut ScrollerHost<A>,
    keys_to_app: &mut KeysToApp,
    key: PlatformKey<'_>,
    text_input_started: bool,
) -> KeyRoute {
    press_key(
        host,
        keys_to_app,
        key,
        Typing {
            repeat: false,
            now: AT_START,
            started: text_input_started,
        },
    )
}

fn with_menu_over_text() -> DocumentApp {
    DocumentApp::holding("I recieve it", (2, 9)).taking_keys_before_text_input()
}

fn routes_and_keys_given_to_app(
    app: DocumentApp,
    keys: &[PlatformKey<'_>],
) -> (Vec<KeyRoute>, Vec<Key>) {
    let mut host = host_of(app);
    let mut keys_to_app = KeysToApp::default();
    let routes = keys
        .iter()
        .map(|key| pressed(&mut host, &mut keys_to_app, *key, true))
        .collect();
    let given = host
        .app()
        .events
        .iter()
        .filter_map(|event| match event {
            HostEventKind::Key(key) => Some(key.key.clone()),
            _ => None,
        })
        .collect();
    (routes, given)
}

#[test]
fn keys_that_type_go_to_the_text_input_system_while_nothing_over_the_text_takes_them() {
    assert_eq!(
        routes_and_keys_given_to_app(DocumentApp::holding("I recieve it", (2, 9)), &[R, RETURN]),
        (vec![KeyRoute::ToInputSystem; 2], vec![])
    );
}

#[test]
fn keys_that_type_go_to_the_app_while_something_over_the_text_takes_them() {
    assert_eq!(
        routes_and_keys_given_to_app(with_menu_over_text(), &[R, RETURN]),
        (
            vec![KeyRoute::Taken; 2],
            vec![Key::Character("r".to_owned()), Key::Named(NamedKey::Enter)]
        )
    );
}

#[test]
fn keys_that_type_go_to_the_text_input_system_while_text_is_composed_under_a_menu() {
    assert_eq!(
        routes_and_keys_given_to_app(with_menu_over_text().composing((2, 9)), &[R, RETURN]),
        (vec![KeyRoute::ToInputSystem; 2], vec![])
    );
}

#[test]
fn a_key_that_types_goes_on_to_the_text_input_system_when_what_is_over_the_text_ignores_it() {
    assert_eq!(
        routes_and_keys_given_to_app(with_menu_over_text().ignoring_events(), &[FULL_STOP]),
        (
            vec![KeyRoute::ToInputSystem],
            vec![Key::Character(".".to_owned())]
        )
    );
}

#[test]
fn return_in_an_open_calendar_sets_its_day_and_goes_to_the_text_again_once_it_has_closed() {
    let mut host = host_of(ControlsApp::new(ControlsPage::Calendar));
    let mut keys_to_app = KeysToApp::default();
    let describes = |host: &ScrollerHost<ControlsApp>, label: &str| {
        host.app()
            .control_descriptions()
            .as_slice()
            .iter()
            .any(|control| control.label == label)
    };
    pressed(&mut host, &mut keys_to_app, RETURN, false);
    host.frame(AT_START);
    let opened = describes(&host, "Day");

    let routes = [LEFT_ARROW, RETURN].map(|key| pressed(&mut host, &mut keys_to_app, key, true));
    host.frame(AT_START);

    assert_eq!(
        (opened, routes, describes(&host, "Day")),
        (true, [KeyRoute::Taken; 2], false)
    );
    assert!(describes(&host, "Day 9 November 2026"));
    assert_eq!(
        pressed(&mut host, &mut keys_to_app, RETURN, true),
        KeyRoute::ToInputSystem
    );
}
