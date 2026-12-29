use host_contract::{AlertButton, AlertButtonKind, ModifierKey, Modifiers};

const FIRST_BUTTON_RETURN: isize = 1000;

/// The key alone that presses a button of an alert.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AlertButtonKey {
    /// Escape.
    Escape,
    /// Return.
    Return,
    /// No key.
    None,
}

impl AlertButtonKey {
    /// The characters `AppKit` knows the key by.
    #[must_use]
    pub const fn equivalent(self) -> &'static str {
        match self {
            Self::Escape => "\u{1b}",
            Self::Return => "\r",
            Self::None => "",
        }
    }
}

/// A button of an alert as `NSAlert` is given it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlacedAlertButton {
    /// Its place among [`PlatformAlert::buttons`](host_contract::PlatformAlert::buttons), from 0.
    pub place_in_alert: usize,
    /// The key that presses it.
    pub key: AlertButtonKey,
    /// Whether it is drawn as one that deletes or loses something.
    pub looks_destructive: bool,
}

/// The buttons of an alert in the order `NSAlert` takes them, which lays the first at the trailing side: the app's from
/// its trailing side on, and `Cancel` last.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AlertButtonsPlaced {
    from_the_trailing_side: Vec<PlacedAlertButton>,
}

impl AlertButtonsPlaced {
    /// Places the app's `buttons`, given from the leading side.
    #[must_use]
    pub fn of(buttons: &[AlertButton]) -> Self {
        let (cancels, others): (Vec<_>, Vec<_>) = (buttons.iter().enumerate().rev())
            .partition(|(_, button)| button.kind == AlertButtonKind::Cancel);
        let from_the_trailing_side = (others.into_iter().chain(cancels))
            .map(|(place_in_alert, button)| PlacedAlertButton {
                place_in_alert,
                key: match button.kind {
                    AlertButtonKind::Cancel => AlertButtonKey::Escape,
                    AlertButtonKind::Default => AlertButtonKey::Return,
                    AlertButtonKind::Destructive => AlertButtonKey::None,
                },
                looks_destructive: button.kind == AlertButtonKind::Destructive,
            })
            .collect();
        Self {
            from_the_trailing_side,
        }
    }

    /// The buttons in the order `NSAlert` takes them.
    #[must_use]
    pub fn from_the_trailing_side(&self) -> &[PlacedAlertButton] {
        &self.from_the_trailing_side
    }

    /// The place among the app's buttons of the one `NSAlert` answers with, or `None` when it closed with none pressed.
    #[must_use]
    pub fn place_pressed(&self, modal_response: isize) -> Option<usize> {
        let index = usize::try_from(modal_response.checked_sub(FIRST_BUTTON_RETURN)?).ok()?;
        Some(self.from_the_trailing_side.get(index)?.place_in_alert)
    }
}

/// The selector `AppKit`'s own Edit menu sends for an item of the menu bar with this key, which an alert's field answers
/// in place of the app, or `None` for any other key.
#[must_use]
pub fn field_editing_selector(key_equivalent: &str, modifiers: Modifiers) -> Option<&'static str> {
    let command = Modifiers::NONE.with(ModifierKey::Command);
    if modifiers == command.with(ModifierKey::Shift) {
        return key_equivalent.eq_ignore_ascii_case("z").then_some("redo:");
    }
    if modifiers != command {
        return None;
    }
    match key_equivalent {
        "x" => Some("cut:"),
        "c" => Some("copy:"),
        "v" => Some("paste:"),
        "a" => Some("selectAll:"),
        "z" => Some("undo:"),
        _ => None,
    }
}
