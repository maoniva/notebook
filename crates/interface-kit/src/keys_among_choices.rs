use host_contract::{Key, KeyEvent, ModifierKey, NamedKey};

/// What a key of a keyboard asks of a set of choices that takes the keys, such as a menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyAmongChoices {
    /// The keys move to another choice, as at an arrow.
    Moves(MoveAmongChoices),
    /// The choice the keys are on is chosen, as at Return and Space.
    Chooses,
    /// A letter or a digit, by which a choice may be found.
    Finds,
}

/// Where the keys move among a set of choices.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MoveAmongChoices {
    /// To the first.
    First,
    /// To the one before, or from the first to the last.
    Previous,
    /// To the one after, or from the last to the first.
    Next,
    /// To the last.
    Last,
}

impl KeyAmongChoices {
    /// What `key` asks of choices one above the other, or `None` for a key they have no use for, as one held with a
    /// modifier key of shortcuts.
    #[must_use]
    pub fn of(key: &KeyEvent) -> Option<Self> {
        if is_of_a_shortcut(key) {
            return None;
        }
        match &key.key {
            Key::Named(NamedKey::ArrowDown) => Some(Self::Moves(MoveAmongChoices::Next)),
            Key::Named(NamedKey::ArrowUp) => Some(Self::Moves(MoveAmongChoices::Previous)),
            Key::Named(NamedKey::Home) => Some(Self::Moves(MoveAmongChoices::First)),
            Key::Named(NamedKey::End) => Some(Self::Moves(MoveAmongChoices::Last)),
            Key::Named(NamedKey::Enter) => Some(Self::Chooses),
            Key::Character(text) if text == " " => Some(Self::Chooses),
            Key::Character(text) if text.chars().all(char::is_alphanumeric) => Some(Self::Finds),
            _ => None,
        }
    }

    /// What `key` asks of choices side by side, among which Left and Right move too.
    #[must_use]
    pub fn of_a_row(key: &KeyEvent) -> Option<Self> {
        match &key.key {
            Key::Named(NamedKey::ArrowLeft) if !is_of_a_shortcut(key) => {
                Some(Self::Moves(MoveAmongChoices::Previous))
            }
            Key::Named(NamedKey::ArrowRight) if !is_of_a_shortcut(key) => {
                Some(Self::Moves(MoveAmongChoices::Next))
            }
            _ => Self::of(key),
        }
    }
}

pub fn is_of_a_shortcut(key: &KeyEvent) -> bool {
    [ModifierKey::Command, ModifierKey::Control, ModifierKey::Alt]
        .into_iter()
        .any(|modifier| key.modifiers.contains(modifier))
}

impl MoveAmongChoices {
    /// The one of `choices` it moves to from the one the keys are `on`, if they are on one.
    #[must_use]
    pub fn among<C: Copy + PartialEq>(self, choices: &[C], on: Option<C>) -> Option<C> {
        let first = choices.first();
        let last = choices.last();
        let place = on.and_then(|on| choices.iter().position(|choice| *choice == on));
        match (self, place) {
            (Self::First, _) | (Self::Next, None) => first,
            (Self::Last, _) | (Self::Previous, None | Some(0)) => last,
            (Self::Next, Some(place)) => choices.get(place + 1).or(first),
            (Self::Previous, Some(place)) => choices.get(place - 1),
        }
        .copied()
    }
}
