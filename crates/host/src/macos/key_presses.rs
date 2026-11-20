use host_contract::{Key, KeyEvent, KeyState, ModifierKey, Modifiers, NamedKey};

/// A key going down or up as `NSEvent` reports it, in its own units: the virtual key code, the characters it
/// types, those it would type with no modifier key but Shift held, and the modifier flags.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlatformKey<'a> {
    /// `keyCode`, the key's place on the keyboard, such as `kVK_LeftArrow`.
    pub key_code: u16,
    /// `characters`, empty for a key that types nothing.
    pub characters: &'a str,
    /// `charactersIgnoringModifiers`.
    pub characters_ignoring_modifiers: &'a str,
    /// `modifierFlags`, as its raw bits.
    pub modifier_flags: usize,
}

/// Who takes a key press first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyTaker {
    /// The platform's text input system, through `interpretKeyEvents:`, which turns it into text, composing text or
    /// an edit command.
    InputSystem,
    /// The app, and the text input system after it when the app ignores it.
    App,
}

const SHIFT_FLAG: usize = 1 << 17;
const CONTROL_FLAG: usize = 1 << 18;
const OPTION_FLAG: usize = 1 << 19;
const COMMAND_FLAG: usize = 1 << 20;

const RETURN_CODE: u16 = 0x24;
const TAB_CODE: u16 = 0x30;
const BACKSPACE_CODE: u16 = 0x33;
const ESCAPE_CODE: u16 = 0x35;
const KEYPAD_ENTER_CODE: u16 = 0x4C;
const HOME_CODE: u16 = 0x73;
const PAGE_UP_CODE: u16 = 0x74;
const FORWARD_DELETE_CODE: u16 = 0x75;
const END_CODE: u16 = 0x77;
const PAGE_DOWN_CODE: u16 = 0x79;
const LEFT_ARROW_CODE: u16 = 0x7B;
const RIGHT_ARROW_CODE: u16 = 0x7C;
const DOWN_ARROW_CODE: u16 = 0x7D;
const UP_ARROW_CODE: u16 = 0x7E;

const NAMED_KEYS: [(u16, NamedKey); 14] = [
    (RETURN_CODE, NamedKey::Enter),
    (KEYPAD_ENTER_CODE, NamedKey::Enter),
    (TAB_CODE, NamedKey::Tab),
    (BACKSPACE_CODE, NamedKey::Backspace),
    (FORWARD_DELETE_CODE, NamedKey::Delete),
    (ESCAPE_CODE, NamedKey::Escape),
    (LEFT_ARROW_CODE, NamedKey::ArrowLeft),
    (RIGHT_ARROW_CODE, NamedKey::ArrowRight),
    (UP_ARROW_CODE, NamedKey::ArrowUp),
    (DOWN_ARROW_CODE, NamedKey::ArrowDown),
    (HOME_CODE, NamedKey::Home),
    (END_CODE, NamedKey::End),
    (PAGE_UP_CODE, NamedKey::PageUp),
    (PAGE_DOWN_CODE, NamedKey::PageDown),
];

/// The key event a key press or release makes, and who takes it first.
///
/// While text is composed, and for a key that types or deletes with no ⌘ or ⌃ held, the text input system takes the
/// press, so that the input methods, dead keys and press-and-hold see it as they would in a native text view. Every
/// other press, such as an arrow, Tab, Escape or a shortcut, goes to the app first, which maps keys to actions. A key
/// held with ⌘ or ⌃ types nothing, so its event has no text.
#[must_use]
pub fn key_event(
    key: PlatformKey<'_>,
    state: KeyState,
    repeat: bool,
    composing: bool,
) -> (KeyEvent, KeyTaker) {
    let modifiers = modifiers_of_flags(key.modifier_flags);
    let named = named_key(key.key_code);
    let shortcut =
        modifiers.contains(ModifierKey::Command) || modifiers.contains(ModifierKey::Control);
    let types = named.is_none()
        && !shortcut
        && !key.characters.is_empty()
        && !key.characters.chars().any(is_control_or_function_key);
    let event = KeyEvent {
        key: named.map_or_else(
            || Key::Character(key.characters_ignoring_modifiers.to_owned()),
            Key::Named,
        ),
        state,
        repeat,
        modifiers,
        text: types.then(|| key.characters.to_owned()),
    };
    let edits_text = matches!(
        named,
        None | Some(NamedKey::Enter | NamedKey::Backspace | NamedKey::Delete)
    );
    let taker = if composing || (!shortcut && edits_text) {
        KeyTaker::InputSystem
    } else {
        KeyTaker::App
    };
    (event, taker)
}

/// The modifier keys `NSEvent`'s modifier flags hold.
#[must_use]
pub fn modifiers_of_flags(modifier_flags: usize) -> Modifiers {
    [
        (SHIFT_FLAG, ModifierKey::Shift),
        (CONTROL_FLAG, ModifierKey::Control),
        (OPTION_FLAG, ModifierKey::Alt),
        (COMMAND_FLAG, ModifierKey::Command),
    ]
    .into_iter()
    .filter(|(flag, _)| modifier_flags & flag != 0)
    .fold(Modifiers::NONE, |held, (_, key)| held.with(key))
}

/// The modifier flags of `modifiers`, as `NSEvent` holds them.
#[must_use]
pub fn modifier_flags(modifiers: Modifiers) -> usize {
    [
        (SHIFT_FLAG, ModifierKey::Shift),
        (CONTROL_FLAG, ModifierKey::Control),
        (OPTION_FLAG, ModifierKey::Alt),
        (COMMAND_FLAG, ModifierKey::Command),
    ]
    .into_iter()
    .filter(|(_, key)| modifiers.contains(*key))
    .fold(0, |flags, (flag, _)| flags | flag)
}

/// The virtual key code of a named key, the first of its keys where it has two.
#[must_use]
pub fn key_code_of(named: NamedKey) -> Option<u16> {
    NAMED_KEYS
        .into_iter()
        .find(|(_, key)| *key == named)
        .map(|(code, _)| code)
}

fn named_key(key_code: u16) -> Option<NamedKey> {
    NAMED_KEYS
        .into_iter()
        .find(|(code, _)| *code == key_code)
        .map(|(_, named)| named)
}

fn is_control_or_function_key(character: char) -> bool {
    const FUNCTION_KEYS: std::ops::RangeInclusive<char> = '\u{F700}'..='\u{F8FF}';
    character.is_control() || FUNCTION_KEYS.contains(&character)
}
