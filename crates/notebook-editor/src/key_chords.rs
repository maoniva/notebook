use std::fmt;

use host_contract::{Key, KeyEvent, KeyState, ModifierKey, Modifiers, NamedKey};

/// The key of a [`KeyChord`]: a key with a name, or a letter.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ChordKey {
    /// A key with a name.
    Named(NamedKey),
    /// A key that types one character other than a digit, such as a letter or `=`, as a small letter when it is a
    /// letter. It matches whatever case the platform reports.
    Letter(char),
    /// A digit key. With Shift held it also matches the character Shift types with the digit on a US layout, such
    /// as `!` for `1`.
    Digit(char),
}

/// A key held with modifier keys that names an action.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct KeyChord {
    /// The key pressed.
    pub key: ChordKey,
    /// Exactly the modifier keys held with it.
    pub modifiers: Modifiers,
}

impl KeyChord {
    pub(crate) fn of(key: &KeyEvent) -> Option<Self> {
        let chord_key = match &key.key {
            Key::Named(named) => ChordKey::Named(*named),
            Key::Character(text) => {
                let mut letters = text.chars().flat_map(char::to_lowercase);
                match (letters.next(), letters.next()) {
                    (Some(letter), None) => chord_key_for(letter, key.modifiers),
                    _ => return None,
                }
            }
        };
        Some(Self {
            key: chord_key,
            modifiers: key.modifiers,
        })
    }

    pub(crate) const fn plain(key: NamedKey) -> Self {
        Self {
            key: ChordKey::Named(key),
            modifiers: Modifiers::NONE,
        }
    }

    pub(crate) const fn letter(letter: char) -> Self {
        Self {
            key: ChordKey::Letter(letter),
            modifiers: Modifiers::NONE,
        }
    }

    pub(crate) const fn digit(digit: char) -> Self {
        Self {
            key: ChordKey::Digit(digit),
            modifiers: Modifiers::NONE,
        }
    }

    pub(crate) const fn with(self, modifier: ModifierKey) -> Self {
        Self {
            key: self.key,
            modifiers: self.modifiers.with(modifier),
        }
    }

    /// The key event a person makes by pressing the chord.
    #[must_use]
    pub fn pressed(self) -> KeyEvent {
        let key = match self.key {
            ChordKey::Named(named) => Key::Named(named),
            ChordKey::Letter(letter) | ChordKey::Digit(letter) => {
                Key::Character(letter.to_string())
            }
        };
        KeyEvent {
            key,
            state: KeyState::Pressed,
            repeat: false,
            modifiers: self.modifiers,
            text: None,
        }
    }
}

impl fmt::Display for KeyChord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (modifier, word) in MODIFIER_WORDS {
            if self.modifiers.contains(modifier) {
                write!(f, "{word}+")?;
            }
        }
        match self.key {
            ChordKey::Named(named) => write!(f, "{named:?}"),
            ChordKey::Letter(letter) | ChordKey::Digit(letter) => {
                write!(f, "{}", letter.to_ascii_uppercase())
            }
        }
    }
}

const MODIFIER_WORDS: [(ModifierKey, &str); 4] = [
    (ModifierKey::Shift, "Shift"),
    (ModifierKey::Control, "Control"),
    (ModifierKey::Alt, "Alt"),
    (ModifierKey::Command, "Command"),
];

const SHIFTED_DIGITS_ON_A_US_LAYOUT: [(char, char); 10] = [
    (')', '0'),
    ('!', '1'),
    ('@', '2'),
    ('#', '3'),
    ('$', '4'),
    ('%', '5'),
    ('^', '6'),
    ('&', '7'),
    ('*', '8'),
    ('(', '9'),
];

fn chord_key_for(character: char, modifiers: Modifiers) -> ChordKey {
    let shifted_digit = SHIFTED_DIGITS_ON_A_US_LAYOUT
        .iter()
        .find(|(shifted, _)| *shifted == character)
        .map(|(_, digit)| *digit)
        .filter(|_| modifiers.contains(ModifierKey::Shift));
    match shifted_digit {
        Some(digit) => ChordKey::Digit(digit),
        None if character.is_ascii_digit() => ChordKey::Digit(character),
        None => ChordKey::Letter(character),
    }
}
