use host_contract::{ModifierKey, Modifiers, NamedKey};

/// Who takes a hardware key press first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyTaker {
    /// The platform's text input system, which turns it into text, composing text or an edit: `interpretKeyEvents:`
    /// on macOS, UIKit's text input on iOS.
    InputSystem,
    /// The app, and the text input system after it when the app ignores it.
    App,
}

/// What the Apple hosts' key rule reads of a key press.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeyFacts {
    /// The key's name, or `None` for a key that types a character.
    pub named: Option<NamedKey>,
    /// The modifier keys held.
    pub modifiers: Modifiers,
    /// Whether text is being composed.
    pub composing: bool,
}

impl KeyFacts {
    /// Whether ⌘ or ⌃ is held, which makes the press a shortcut that types nothing.
    #[must_use]
    pub const fn is_shortcut(&self) -> bool {
        self.modifiers.contains(ModifierKey::Command)
            || self.modifiers.contains(ModifierKey::Control)
    }

    /// Who takes the press first on macOS: the text input system while text is composed and for a key that types or
    /// deletes with no ⌘ or ⌃ held, so that the input methods, dead keys and press-and-hold see it as they would in a
    /// native text view; the app for every other press, such as an arrow, Tab, Escape or a shortcut, which it maps
    /// to actions.
    #[must_use]
    pub const fn taker(&self) -> KeyTaker {
        let edits_text = matches!(
            self.named,
            None | Some(NamedKey::Enter | NamedKey::Backspace | NamedKey::Delete)
        );
        if self.composing || (!self.is_shortcut() && edits_text) {
            KeyTaker::InputSystem
        } else {
            KeyTaker::App
        }
    }

    /// Who takes the press first on iOS: as on macOS, and also UIKit for an arrow with ⇧ and no other modifier,
    /// which UIKit extends the selection by itself, keeping one extended backwards, and for ⌘V when `is_v` says the
    /// key is V, which UIKit sends as `paste:` as its edit menu's Paste does, so that iOS lets the app read what
    /// another app copied.
    #[must_use]
    pub fn taker_on_ios(&self, is_v: bool) -> KeyTaker {
        let extends_by_arrow = self.modifiers.contains(ModifierKey::Shift)
            && !self.is_shortcut()
            && !self.modifiers.contains(ModifierKey::Alt)
            && matches!(
                self.named,
                Some(
                    NamedKey::ArrowLeft
                        | NamedKey::ArrowRight
                        | NamedKey::ArrowUp
                        | NamedKey::ArrowDown
                )
            );
        let pastes = is_v && self.modifiers == Modifiers::NONE.with(ModifierKey::Command);
        if extends_by_arrow || pastes {
            KeyTaker::InputSystem
        } else {
            self.taker()
        }
    }
}
