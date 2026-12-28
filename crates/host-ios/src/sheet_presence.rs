use host_apple::SheetChange;

/// What the iOS host does to `UIKit`'s sheet for what the app asked.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SheetStep {
    /// Present a sheet with this much height inside.
    Present {
        /// The height the app wants, in points.
        height: f32,
    },
    /// Give the sheet that shows this height.
    GiveHeight {
        /// The height the app wants, in points.
        height: f32,
    },
    /// Dismiss the sheet that shows.
    Dismiss,
}

/// The one platform sheet from being presented to being gone. `UIKit` presents none while the last one still moves
/// away, so one the app asks for meanwhile waits until that one is gone.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum SheetPresence {
    /// None shows.
    #[default]
    Gone,
    /// One shows, for this height.
    Shown {
        /// The height the app asked for last.
        height: f32,
    },
    /// The app closed the last one, and it still moves away.
    Leaving {
        /// The height of the sheet the app asked for since, if it did.
        then_present: Option<f32>,
    },
}

impl SheetPresence {
    /// The step to take now for what the app asked, if any.
    pub fn asked(&mut self, change: SheetChange) -> Option<SheetStep> {
        match (*self, change) {
            (Self::Gone, SheetChange::Show { height }) => {
                *self = Self::Shown { height };
                Some(SheetStep::Present { height })
            }
            (Self::Shown { height: before }, SheetChange::Show { height }) => {
                *self = Self::Shown { height };
                (before.total_cmp(&height).is_ne()).then_some(SheetStep::GiveHeight { height })
            }
            (Self::Shown { .. }, SheetChange::Close) => {
                *self = Self::Leaving { then_present: None };
                Some(SheetStep::Dismiss)
            }
            (Self::Leaving { .. }, SheetChange::Show { height }) => {
                *self = Self::Leaving {
                    then_present: Some(height),
                };
                None
            }
            (Self::Leaving { .. }, SheetChange::Close) => {
                *self = Self::Leaving { then_present: None };
                None
            }
            (Self::Gone, SheetChange::Close) => None,
        }
    }

    /// Notes that the sheet is gone from the screen, and gives the step to take then: presenting the one asked for
    /// meanwhile.
    pub const fn gone(&mut self) -> Option<SheetStep> {
        if let Self::Leaving {
            then_present: Some(height),
        } = *self
        {
            *self = Self::Shown { height };
            return Some(SheetStep::Present { height });
        }
        *self = Self::Gone;
        None
    }
}
