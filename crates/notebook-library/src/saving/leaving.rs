use notebook_model::Time;

use super::Saving;

/// Whether the person left the app since the last save, so that a save is due for the time alone.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Leaving {
    /// They did not.
    #[default]
    No,
    /// They did, and no save says so yet.
    Unsaved,
}

impl Saving {
    pub const fn take_in_last_in_use(&mut self, last_in_use: Option<Time>) {
        self.last_in_use_at_open = last_in_use;
    }

    pub const fn last_in_use_at_open(&self) -> Option<Time> {
        self.last_in_use_at_open
    }

    pub const fn person_left(&mut self, now: Time) {
        self.leaving = Leaving::Unsaved;
        self.left_at = Some(now);
    }

    pub const fn person_came_back(&mut self) -> Option<Time> {
        self.left_at.take()
    }

    pub(super) fn last_in_use(&self, now: Time) -> Time {
        self.left_at.unwrap_or(now)
    }

    pub(super) fn keep_leaving_unsaved_again(&mut self, sent: Leaving) {
        if sent == Leaving::Unsaved {
            self.leaving = Leaving::Unsaved;
        }
    }
}
