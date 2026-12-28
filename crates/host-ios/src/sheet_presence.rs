use host_apple::SheetChange;

/// What the iOS host does to `UIKit`'s sheet for what the app asked.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SheetStep {
    /// Present a sheet with this much height inside.
    Present {
        /// The height the app wants, in points.
        height: f32,
        /// The sheet's own number, by which its end is told.
        number: u64,
    },
    /// Give the sheet that shows this height.
    GiveHeight {
        /// The height the app wants, in points.
        height: f32,
    },
    /// Dismiss the sheet that shows.
    Dismiss,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum LastSheet {
    #[default]
    Gone,
    WaitingToBePresented {
        height: f32,
    },
    Shown {
        height: f32,
    },
    Leaving {
        then_present: Option<f32>,
    },
}

/// The one platform sheet from being presented to being gone, and a dismissal the app has yet to be told of.
///
/// `UIKit` presents none while the last one still moves away, so one the app asks for meanwhile waits until that one is
/// gone. Each sheet has a number of its own, so that word of one that is gone is not taken for word of the next.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SheetPresence {
    last: LastSheet,
    number: u64,
    dismissal_untold: bool,
}

impl SheetPresence {
    /// The step to take now for what the app asked, if any. A height it asked before it is told that its sheet was
    /// dismissed was for that sheet, and is dropped. A sheet it closes needs no word of its dismissal any more, so
    /// that the next it asks for is presented, also when both come as one change.
    pub fn asked(&mut self, change: SheetChange) -> Option<SheetStep> {
        if self.dismissal_untold {
            let after_a_close = match change {
                SheetChange::Show { after_a_close, .. } => after_a_close,
                SheetChange::Close => true,
            };
            if !after_a_close {
                return None;
            }
            self.dismissal_untold = false;
        }
        match (self.last, change) {
            (
                LastSheet::Gone | LastSheet::WaitingToBePresented { .. },
                SheetChange::Show { height, .. },
            ) => Some(self.present(height)),
            (LastSheet::Shown { height: before }, SheetChange::Show { height, .. }) => {
                self.last = LastSheet::Shown { height };
                (before.total_cmp(&height).is_ne()).then_some(SheetStep::GiveHeight { height })
            }
            (LastSheet::Shown { .. }, SheetChange::Close) => {
                self.last = LastSheet::Leaving { then_present: None };
                Some(SheetStep::Dismiss)
            }
            (LastSheet::Leaving { .. }, SheetChange::Show { height, .. }) => {
                self.last = LastSheet::Leaving {
                    then_present: Some(height),
                };
                None
            }
            (LastSheet::Leaving { .. }, SheetChange::Close) => {
                self.last = LastSheet::Leaving { then_present: None };
                None
            }
            (LastSheet::Gone | LastSheet::WaitingToBePresented { .. }, SheetChange::Close) => {
                self.last = LastSheet::Gone;
                None
            }
        }
    }

    /// Notes that the host was too busy to present the sheet it was just given the step for, which [`Self::waiting`] gives
    /// again unless the app closes that sheet first.
    pub const fn presenting_waits(&mut self) {
        if let LastSheet::Shown { height } = self.last {
            self.last = LastSheet::WaitingToBePresented { height };
        }
    }

    /// The step that presents the sheet that waits, if one does.
    pub const fn waiting(&mut self) -> Option<SheetStep> {
        match self.last {
            LastSheet::WaitingToBePresented { height } => Some(self.present(height)),
            _ => None,
        }
    }

    /// Notes that the person dismissed the sheet of this number, or that `UIKit` could not show it, which the app is to
    /// be told of unless it closed that sheet itself. Gives the step to take then, as [`Self::left`] does.
    pub const fn dismissed(&mut self, number: u64) -> Option<SheetStep> {
        if number == self.number && matches!(self.last, LastSheet::Shown { .. }) {
            self.last = LastSheet::Gone;
            self.dismissal_untold = true;
            return None;
        }
        self.left(number)
    }

    /// Notes that the sheet of this number, which the app closed, is off the screen, and gives the step to take then:
    /// presenting the one asked for meanwhile.
    pub const fn left(&mut self, number: u64) -> Option<SheetStep> {
        let LastSheet::Leaving { then_present } = self.last else {
            return None;
        };
        if number != self.number {
            return None;
        }
        self.last = LastSheet::Gone;
        match then_present {
            Some(height) => Some(self.present(height)),
            None => None,
        }
    }

    /// Whether the app has yet to be told that its sheet was dismissed.
    #[must_use]
    pub const fn dismissal_is_untold(&self) -> bool {
        self.dismissal_untold
    }

    /// Notes that the app has been told that its sheet was dismissed.
    pub const fn dismissal_told(&mut self) {
        self.dismissal_untold = false;
    }

    const fn present(&mut self, height: f32) -> SheetStep {
        self.last = LastSheet::Shown { height };
        self.number += 1;
        SheetStep::Present {
            height,
            number: self.number,
        }
    }
}
