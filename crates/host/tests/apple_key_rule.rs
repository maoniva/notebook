use host::apple::{KeyFacts, KeyTaker};
use host_contract::{ModifierKey, Modifiers, NamedKey};

const fn facts(named: Option<NamedKey>, modifiers: Modifiers, composing: bool) -> KeyFacts {
    KeyFacts {
        named,
        modifiers,
        composing,
    }
}

const NONE: Modifiers = Modifiers::NONE;

fn held(keys: &[ModifierKey]) -> Modifiers {
    keys.iter().fold(NONE, |held, key| held.with(*key))
}

#[test]
fn a_typing_key_goes_to_the_input_system_and_a_shortcut_or_an_arrow_to_the_app() {
    let shift = held(&[ModifierKey::Shift]);
    let command = held(&[ModifierKey::Command]);
    assert_eq!(
        [
            facts(None, NONE, false).taker(),
            facts(None, shift, false).taker(),
            facts(Some(NamedKey::Backspace), NONE, false).taker(),
            facts(None, command, false).taker(),
            facts(Some(NamedKey::ArrowLeft), NONE, false).taker(),
            facts(Some(NamedKey::ArrowLeft), shift, false).taker(),
            facts(Some(NamedKey::ArrowLeft), command, true).taker(),
        ],
        [
            KeyTaker::InputSystem,
            KeyTaker::InputSystem,
            KeyTaker::InputSystem,
            KeyTaker::App,
            KeyTaker::App,
            KeyTaker::App,
            KeyTaker::InputSystem,
        ]
    );
}

#[test]
fn on_ios_an_arrow_with_shift_alone_and_command_v_go_to_the_input_system() {
    let shift = held(&[ModifierKey::Shift]);
    let shift_alt = held(&[ModifierKey::Shift, ModifierKey::Alt]);
    let command = held(&[ModifierKey::Command]);
    let command_shift = held(&[ModifierKey::Command, ModifierKey::Shift]);
    assert_eq!(
        [
            facts(Some(NamedKey::ArrowUp), shift, false).taker_on_ios(false),
            facts(Some(NamedKey::ArrowUp), shift_alt, false).taker_on_ios(false),
            facts(Some(NamedKey::ArrowUp), NONE, false).taker_on_ios(false),
            facts(None, command, false).taker_on_ios(true),
            facts(None, command_shift, false).taker_on_ios(true),
            facts(None, command, false).taker_on_ios(false),
        ],
        [
            KeyTaker::InputSystem,
            KeyTaker::App,
            KeyTaker::App,
            KeyTaker::InputSystem,
            KeyTaker::App,
            KeyTaker::App,
        ]
    );
}

#[test]
fn on_ios_the_keys_to_extend_to_a_note_end_go_to_the_app() {
    let command_shift = held(&[ModifierKey::Command, ModifierKey::Shift]);
    assert_eq!(
        [
            facts(Some(NamedKey::ArrowUp), command_shift, false).taker_on_ios(false),
            facts(Some(NamedKey::ArrowDown), command_shift, false).taker_on_ios(false),
        ],
        [KeyTaker::App, KeyTaker::App]
    );
}
