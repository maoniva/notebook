use super::trace_entries::MenuMoment;

/// An input a trace gives a menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuInput {
    /// The click on the menu's button.
    Asked,
    /// Escape.
    Dismissed,
}

/// What a look for the window of an open menu of the platform's is waiting to see, after each input a trace gives the
/// menu.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AwaitedMenuWindow {
    awaited: Option<MenuMoment>,
    was_shown: bool,
    showed_at_last_look: bool,
}

impl AwaitedMenuWindow {
    /// Waits for what follows `input`: the window's first sight once the menu was asked for, and its going once the
    /// menu was dismissed. A menu dismissed before its window was seen is waited for no longer.
    pub fn input_given(&mut self, input: MenuInput) {
        self.awaited = match input {
            MenuInput::Asked => {
                self.was_shown = false;
                Some(MenuMoment::Shown)
            }
            MenuInput::Dismissed => self.was_shown.then_some(MenuMoment::Gone),
        };
    }

    /// Whether there is anything to look for.
    #[must_use]
    pub const fn waits(&self) -> bool {
        self.awaited.is_some()
    }

    /// The moment a look saw, if it is the awaited one, given whether the window showed or `None` when the look
    /// failed. A window that already showed at the look before is an earlier menu's, and no first sight.
    pub fn looked(&mut self, window_shows: Option<bool>) -> Option<MenuMoment> {
        let moment = self.awaited?;
        let shows = window_shows?;
        let showed_before = std::mem::replace(&mut self.showed_at_last_look, shows);
        let seen = match moment {
            MenuMoment::Shown => shows && !showed_before,
            _ => !shows,
        };
        if !seen {
            return None;
        }
        self.was_shown = shows;
        self.awaited.take()
    }
}
