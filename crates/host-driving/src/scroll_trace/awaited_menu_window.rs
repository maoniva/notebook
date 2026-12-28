use super::trace_entries::MenuMoment;

/// What a look for the window of an open menu of the platform's is waiting to see, after each input a trace gives the
/// menu.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AwaitedMenuWindow {
    awaited: Option<MenuMoment>,
    was_shown: bool,
}

impl AwaitedMenuWindow {
    /// Waits for what follows `input`: the window's first sight once the menu was asked for, and its going once the
    /// menu was dismissed. A menu dismissed before its window was seen is waited for no longer.
    pub fn input_given(&mut self, input: MenuMoment) {
        self.awaited = match input {
            MenuMoment::Asked => {
                self.was_shown = false;
                Some(MenuMoment::Shown)
            }
            MenuMoment::Dismissed => self.was_shown.then_some(MenuMoment::Gone),
            MenuMoment::Shown | MenuMoment::Gone => self.awaited,
        };
    }

    /// Whether there is anything to look for.
    #[must_use]
    pub const fn waits(&self) -> bool {
        self.awaited.is_some()
    }

    /// The moment a look saw, if it is the awaited one, given whether the window showed or `None` when the look
    /// failed.
    pub fn looked(&mut self, window_shows: Option<bool>) -> Option<MenuMoment> {
        let moment = self.awaited?;
        if window_shows? != (moment == MenuMoment::Shown) {
            return None;
        }
        self.was_shown = moment == MenuMoment::Shown;
        self.awaited.take()
    }
}
