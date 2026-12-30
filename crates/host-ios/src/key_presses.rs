use std::cell::RefCell;

use host_contract::{
    EventOutcome, Key, KeyEvent, KeyState, ModifierKey, Modifiers, NamedKey, can_be_typed,
};

use host_apple::{KeyFacts, KeyTaker};
use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_foundation::NSSet;
use objc2_ui_kit::{UIKey, UIKeyModifierFlags, UIKeyboardHIDUsage, UIPress};

use crate::scroll_view::HostScrollView;

/// The hardware keys that are down and whose press the app took from one responder, so that their release follows it.
#[derive(Debug, Default)]
pub struct KeysAppTook {
    codes: RefCell<Vec<isize>>,
}

impl KeysAppTook {
    /// Offers the app of `scroll_view` each of `presses` that is a key's and the app's to take first, and gives the
    /// presses it did not take, if any: all of them without a scroll view. While text is `composing` no key is the
    /// app's.
    pub fn offer_keys_the_app_takes_first(
        &self,
        presses: &NSSet<UIPress>,
        scroll_view: Option<&HostScrollView>,
        composing: bool,
    ) -> Option<Retained<NSSet<UIPress>>> {
        self.offer(presses, scroll_view, composing, |taker| {
            taker == KeyTaker::App
        })
    }

    /// Offers the app of `scroll_view` each of `presses` that is a key's, also one that types, where no text input is
    /// there to take it, and gives the presses the app did not take, if any: all of them without a scroll view.
    pub fn offer_every_press(
        &self,
        presses: &NSSet<UIPress>,
        scroll_view: Option<&HostScrollView>,
    ) -> Option<Retained<NSSet<UIPress>>> {
        self.offer(presses, scroll_view, false, |_| true)
    }

    fn offer(
        &self,
        presses: &NSSet<UIPress>,
        scroll_view: Option<&HostScrollView>,
        composing: bool,
        goes_to_app: impl Fn(KeyTaker) -> bool,
    ) -> Option<Retained<NSSet<UIPress>>> {
        let Some(scroll_view) = scroll_view else {
            return left_over(&presses.to_vec());
        };
        let mtm = MainThreadMarker::from(scroll_view);
        let rest: Vec<_> = (presses.iter())
            .filter(|press| {
                let Some(key) = press.key(mtm) else {
                    return true;
                };
                let (key_event, taker) = key_event(&key, KeyState::Pressed, composing);
                let handled = goes_to_app(taker)
                    && scroll_view.with_host(|host, now| host.send_key(key_event, now))
                        == Some(EventOutcome::Handled);
                if handled {
                    scroll_view.note_typing();
                    self.codes.borrow_mut().push(key.keyCode().0);
                }
                scroll_view.note_happening(
                    "key pressed",
                    &format!("code={} taken_by_app={handled}", key.keyCode().0),
                );
                !handled
            })
            .collect();
        left_over(&rest)
    }

    /// Tells the app of `scroll_view` of the release of each of `presses` that it took, and gives the others, if
    /// any: all of them without a scroll view.
    pub fn tell_released(
        &self,
        presses: &NSSet<UIPress>,
        scroll_view: Option<&HostScrollView>,
    ) -> Option<Retained<NSSet<UIPress>>> {
        let Some(scroll_view) = scroll_view else {
            return left_over(&presses.to_vec());
        };
        let mtm = MainThreadMarker::from(scroll_view);
        let rest: Vec<_> = (presses.iter())
            .filter(|press| {
                let Some(key) = press.key(mtm).filter(|key| self.forget(key.keyCode().0)) else {
                    return true;
                };
                let (key_event, _) = key_event(&key, KeyState::Released, false);
                scroll_view.with_host(|host, now| host.send_key(key_event, now));
                false
            })
            .collect();
        left_over(&rest)
    }

    fn forget(&self, code: isize) -> bool {
        let mut codes = self.codes.borrow_mut();
        let place = codes.iter().position(|taken| *taken == code);
        place.map(|place| codes.remove(place)).is_some()
    }
}

fn left_over(presses: &[Retained<UIPress>]) -> Option<Retained<NSSet<UIPress>>> {
    (!presses.is_empty()).then(|| NSSet::from_retained_slice(presses))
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
    let event = KeyEvent {
        key: named.map_or_else(
            || Key::Character(key.charactersIgnoringModifiers().to_string()),
            Key::Named,
        ),
        state,
        repeat: false,
        modifiers,
        text: can_be_typed(&characters).then_some(characters),
    };
    let facts = KeyFacts {
        named,
        modifiers,
        composing,
    };
    (
        event,
        facts.taker_on_ios(key.keyCode() == UIKeyboardHIDUsage::KeyboardV),
    )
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
