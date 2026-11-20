use host_contract::{Key, KeyEvent, KeyState, ModifierKey, Modifiers, NamedKey};
use objc2_ui_kit::{UIKey, UIKeyModifierFlags, UIKeyboardHIDUsage};

/// Who takes a hardware key press first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyTaker {
    /// UIKit, whose text input system turns it into text or an edit through the text input view.
    Platform,
    /// The app, and UIKit after it when the app ignores it.
    App,
}

/// The key event a hardware key press makes, and who takes it first.
///
/// While text is composed, and for a key that types or deletes with no ⌘ or ⌃ held, UIKit takes the press, so that
/// autocorrection, capitals and the input methods see it as they see the on-screen keyboard. Every other press,
/// such as an arrow, Tab, Escape or a shortcut, goes to the app first, which maps keys to actions. An arrow with ⇧
/// and no other modifier goes to UIKit, which extends the selection itself and keeps one extended backwards, where it
/// set a caret after the app extended it. ⌘V goes to UIKit, which sends `paste:` as its edit menu's Paste does: iOS
/// lets the app read what another app copied then, and asks the person to allow a read that follows a ⌘V the app
/// took as a key.
pub fn key_event(key: &UIKey, state: KeyState, composing: bool) -> (KeyEvent, KeyTaker) {
    let flags = key.modifierFlags();
    let modifiers = modifiers(flags);
    let named = named_key(key.keyCode());
    let characters = key.characters().to_string();
    let typed = !characters.is_empty() && !characters.chars().any(char::is_control);
    let event = KeyEvent {
        key: named.map_or_else(
            || Key::Character(key.charactersIgnoringModifiers().to_string()),
            Key::Named,
        ),
        state,
        repeat: false,
        modifiers,
        text: typed.then_some(characters),
    };
    let shortcut =
        modifiers.contains(ModifierKey::Command) || modifiers.contains(ModifierKey::Control);
    let edits_text = matches!(
        named,
        None | Some(NamedKey::Enter | NamedKey::Backspace | NamedKey::Delete)
    );
    let extends_by_arrow = modifiers.contains(ModifierKey::Shift)
        && !shortcut
        && !modifiers.contains(ModifierKey::Alt)
        && matches!(
            named,
            Some(
                NamedKey::ArrowLeft
                    | NamedKey::ArrowRight
                    | NamedKey::ArrowUp
                    | NamedKey::ArrowDown
            )
        );
    let pastes = modifiers == Modifiers::NONE.with(ModifierKey::Command)
        && key.keyCode() == UIKeyboardHIDUsage::KeyboardV;
    let taker = if composing || (!shortcut && edits_text) || extends_by_arrow || pastes {
        KeyTaker::Platform
    } else {
        KeyTaker::App
    };
    (event, taker)
}

fn modifiers(flags: UIKeyModifierFlags) -> Modifiers {
    [
        (UIKeyModifierFlags::Shift, ModifierKey::Shift),
        (UIKeyModifierFlags::Control, ModifierKey::Control),
        (UIKeyModifierFlags::Alternate, ModifierKey::Alt),
        (UIKeyModifierFlags::Command, ModifierKey::Command),
    ]
    .into_iter()
    .filter(|(flag, _)| flags.contains(*flag))
    .fold(Modifiers::NONE, |held, (_, key)| held.with(key))
}

fn named_key(code: UIKeyboardHIDUsage) -> Option<NamedKey> {
    [
        (UIKeyboardHIDUsage::KeyboardReturnOrEnter, NamedKey::Enter),
        (UIKeyboardHIDUsage::KeypadEnter, NamedKey::Enter),
        (UIKeyboardHIDUsage::KeyboardEscape, NamedKey::Escape),
        (
            UIKeyboardHIDUsage::KeyboardDeleteOrBackspace,
            NamedKey::Backspace,
        ),
        (UIKeyboardHIDUsage::KeyboardDeleteForward, NamedKey::Delete),
        (UIKeyboardHIDUsage::KeyboardTab, NamedKey::Tab),
        (UIKeyboardHIDUsage::KeyboardLeftArrow, NamedKey::ArrowLeft),
        (UIKeyboardHIDUsage::KeyboardRightArrow, NamedKey::ArrowRight),
        (UIKeyboardHIDUsage::KeyboardUpArrow, NamedKey::ArrowUp),
        (UIKeyboardHIDUsage::KeyboardDownArrow, NamedKey::ArrowDown),
        (UIKeyboardHIDUsage::KeyboardHome, NamedKey::Home),
        (UIKeyboardHIDUsage::KeyboardEnd, NamedKey::End),
        (UIKeyboardHIDUsage::KeyboardPageUp, NamedKey::PageUp),
        (UIKeyboardHIDUsage::KeyboardPageDown, NamedKey::PageDown),
    ]
    .into_iter()
    .find(|(usage, _)| *usage == code)
    .map(|(_, named)| named)
}
