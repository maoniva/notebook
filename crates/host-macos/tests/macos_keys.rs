use host_contract::{
    Key, KeyEvent, KeyState, ModifierKey, Modifiers, NamedKey, TextCommand, TextDirection, TextUnit,
};
use host_macos::{KeyTaker, PlatformKey, key_event, standard_selector, text_command_for_selector};

const SHIFT: usize = 1 << 17;
const OPTION: usize = 1 << 19;
const COMMAND: usize = 1 << 20;

const fn key(
    key_code: u16,
    characters: &'static str,
    modifier_flags: usize,
) -> PlatformKey<'static> {
    PlatformKey {
        key_code,
        characters,
        characters_ignoring_modifiers: characters,
        modifier_flags,
    }
}

#[test]
fn a_letter_types_its_characters_and_goes_to_the_text_input_system_first() {
    let a = PlatformKey {
        characters_ignoring_modifiers: "a",
        ..key(0x00, "A", SHIFT)
    };

    assert_eq!(
        key_event(a, KeyState::Pressed, false, false),
        (
            KeyEvent {
                key: Key::Character("a".to_owned()),
                state: KeyState::Pressed,
                repeat: false,
                modifiers: Modifiers::NONE.with(ModifierKey::Shift),
                text: Some("A".to_owned()),
            },
            KeyTaker::InputSystem
        )
    );
}

#[test]
fn a_shortcut_types_nothing_and_goes_to_the_app_first() {
    assert_eq!(
        key_event(key(0x0B, "b", COMMAND), KeyState::Pressed, false, false),
        (
            KeyEvent {
                key: Key::Character("b".to_owned()),
                state: KeyState::Pressed,
                repeat: false,
                modifiers: Modifiers::NONE.with(ModifierKey::Command),
                text: None,
            },
            KeyTaker::App
        )
    );
}

#[test]
fn an_arrow_goes_to_the_app_first_and_types_nothing() {
    let (event, taker) = key_event(
        key(0x7B, "\u{F702}", OPTION),
        KeyState::Pressed,
        true,
        false,
    );

    assert_eq!(event.key, Key::Named(NamedKey::ArrowLeft));
    assert_eq!(event.text, None);
    assert!(event.repeat);
    assert_eq!(taker, KeyTaker::App);
}

#[test]
fn return_and_backspace_go_to_the_text_input_system_first() {
    let takers = [(0x24, "\r"), (0x33, "\u{7F}"), (0x75, "\u{F728}")].map(|(code, characters)| {
        key_event(key(code, characters, 0), KeyState::Pressed, false, false)
    });

    assert_eq!(
        takers.map(|(event, taker)| (event.key, event.text, taker)),
        [
            (Key::Named(NamedKey::Enter), None, KeyTaker::InputSystem),
            (Key::Named(NamedKey::Backspace), None, KeyTaker::InputSystem),
            (Key::Named(NamedKey::Delete), None, KeyTaker::InputSystem),
        ]
    );
}

#[test]
fn while_text_is_composed_every_key_goes_to_the_text_input_system() {
    let (_, taker) = key_event(key(0x7B, "\u{F702}", 0), KeyState::Pressed, false, true);

    assert_eq!(taker, KeyTaker::InputSystem);
}

#[test]
fn appkit_s_editing_selectors_name_the_contract_s_text_commands() {
    let commands = [
        "insertNewline:",
        "deleteBackward:",
        "deleteWordForward:",
        "moveWordLeftAndModifySelection:",
        "moveToEndOfDocument:",
        "paste:",
        "italic:",
        "deleteToBeginningOfLine:",
        "moveToBeginningOfLine:",
        "insertTab:",
    ]
    .map(text_command_for_selector);

    assert_eq!(
        commands,
        [
            Some(TextCommand::InsertLineBreak),
            Some(TextCommand::Delete {
                direction: TextDirection::Backward,
                unit: TextUnit::Character,
            }),
            Some(TextCommand::Delete {
                direction: TextDirection::Forward,
                unit: TextUnit::Word,
            }),
            Some(TextCommand::Move {
                direction: TextDirection::Backward,
                unit: TextUnit::Word,
                extend: true,
            }),
            Some(TextCommand::Move {
                direction: TextDirection::Forward,
                unit: TextUnit::Document,
                extend: false,
            }),
            Some(TextCommand::Paste),
            Some(TextCommand::ToggleItalic),
            Some(TextCommand::Delete {
                direction: TextDirection::Backward,
                unit: TextUnit::Line,
            }),
            None,
            None,
        ]
    );
}

#[test]
fn the_standard_key_bindings_give_the_selectors_a_plain_keyboard_layout_sends() {
    let option = Modifiers::NONE.with(ModifierKey::Alt);
    let shift = Modifiers::NONE.with(ModifierKey::Shift);
    let command = Modifiers::NONE.with(ModifierKey::Command);

    assert_eq!(
        [
            standard_selector(NamedKey::Enter, Modifiers::NONE),
            standard_selector(NamedKey::Backspace, option),
            standard_selector(NamedKey::Backspace, command),
            standard_selector(NamedKey::ArrowRight, shift),
            standard_selector(NamedKey::Unidentified, Modifiers::NONE),
        ],
        [
            Some("insertNewline:"),
            Some("deleteWordBackward:"),
            Some("deleteToBeginningOfLine:"),
            Some("moveRightAndModifySelection:"),
            None,
        ]
    );
}
