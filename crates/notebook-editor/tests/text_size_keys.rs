use host_contract::{Key, KeyConventions, KeyEvent, KeyState, ModifierKey, Modifiers};
use notebook_editor::{NamedAction, TextSizeChange, action_for_key};

fn pressed(character: &str, held: &[ModifierKey]) -> KeyEvent {
    KeyEvent {
        key: Key::Character(character.to_owned()),
        state: KeyState::Pressed,
        repeat: false,
        modifiers: held
            .iter()
            .fold(Modifiers::NONE, |modifiers, key| modifiers.with(*key)),
        text: None,
    }
}

fn text_size_change(key: &KeyEvent, conventions: KeyConventions) -> Option<TextSizeChange> {
    match action_for_key(key, conventions) {
        Some(NamedAction::ChangeTextSize(change)) => Some(change),
        _ => None,
    }
}

#[test]
fn control_with_equals_or_plus_makes_the_text_larger_and_with_minus_or_underscore_smaller() {
    use ModifierKey::{Control, Shift};
    use TextSizeChange::{Larger, Smaller};
    let keys = [
        pressed("=", &[Control]),
        pressed("+", &[Control, Shift]),
        pressed("+", &[Control]),
        pressed("-", &[Control]),
        pressed("_", &[Control, Shift]),
    ];
    assert_eq!(
        keys.map(|key| text_size_change(&key, KeyConventions::ControlKey)),
        [
            Some(Larger),
            Some(Larger),
            Some(Larger),
            Some(Smaller),
            Some(Smaller)
        ]
    );
}

#[test]
fn control_with_zero_gives_the_default_text_size_but_not_with_shift_held() {
    use ModifierKey::{Control, Shift};
    let keys = [
        pressed("0", &[Control]),
        pressed(")", &[Control, Shift]),
        pressed("0", &[Control, Shift]),
    ];
    assert_eq!(
        keys.map(|key| text_size_change(&key, KeyConventions::ControlKey)),
        [Some(TextSizeChange::Default), None, None]
    );
}

#[test]
fn under_the_command_key_only_command_changes_the_text_size() {
    use ModifierKey::{Alt, Command, Control};
    let keys = [
        pressed("=", &[Command]),
        pressed("=", &[Control]),
        pressed("=", &[Command, Alt]),
        pressed("=", &[]),
    ];
    assert_eq!(
        keys.map(|key| text_size_change(&key, KeyConventions::CommandKey)),
        [Some(TextSizeChange::Larger), None, None, None]
    );
}
