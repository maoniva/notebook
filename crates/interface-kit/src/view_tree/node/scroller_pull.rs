use host_contract::ScrollerMotion;

/// What the moves of a host's scroller make of a pull, which its scroll view hands on: a drag that finds the content at
/// its start and moves it back from there, or one that catches the scroller on its way back from a pull, whichever way it
/// goes. From there until the next drag the content goes no further back than its start, and scrolls only while the
/// scroller lies past it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ScrollerPull {
    /// The scroller's moves scroll the content.
    Scrolls,
    /// A drag found the content at its start, with the scroller at `from`, and has not moved it yet.
    NotYetMoved { from: f64 },
    /// The last move began a pull, which went `distance` so far, less than 0 when it goes forward from where it caught
    /// the scroller.
    Began { from: f64, distance: f64 },
    /// The last move carried the pull on, which went `distance` so far.
    GoesOn { from: f64, distance: f64 },
    /// The pull was let go: the last move was no drag, and lies `distance` from where the pull began.
    LetGo { from: f64, distance: f64 },
}

/// Where a move of a host's scroller left it, and why it moved.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScrollerMoveSeen {
    pub scroller_offset: f64,
    pub motion: ScrollerMotion,
}

impl ScrollerPull {
    /// The pull after the scroller moved from `before` to `now`, for a scroll view that hands a pull on when
    /// `hands_on` says so.
    pub fn after_move(
        self,
        before: ScrollerMoveSeen,
        now: ScrollerMoveSeen,
        hands_on: bool,
    ) -> Self {
        if now.motion != ScrollerMotion::Dragging {
            return match self {
                Self::Began { from, .. } | Self::GoesOn { from, .. } | Self::LetGo { from, .. } => {
                    Self::LetGo {
                        from,
                        distance: from - now.scroller_offset,
                    }
                }
                Self::Scrolls | Self::NotYetMoved { .. } => Self::Scrolls,
            };
        }
        let under_way = if before.motion == ScrollerMotion::Dragging {
            self
        } else if hands_on
            && self.content_offset(before.scroller_offset) >= 0.0
            && before.scroller_offset <= 0.0
        {
            Self::NotYetMoved {
                from: before.scroller_offset,
            }
        } else {
            Self::Scrolls
        };
        match under_way {
            Self::NotYetMoved { from } => {
                let caught_on_its_way_back = from < 0.0;
                if now.scroller_offset < from || caught_on_its_way_back {
                    Self::Began {
                        from,
                        distance: from - now.scroller_offset,
                    }
                } else if now.scroller_offset > from {
                    Self::Scrolls
                } else {
                    under_way
                }
            }
            Self::Began { from, .. } | Self::GoesOn { from, .. } => Self::GoesOn {
                from,
                distance: from - now.scroller_offset,
            },
            Self::Scrolls | Self::LetGo { .. } => Self::Scrolls,
        }
    }

    /// How far the content is drawn moved from its start while the scroller is at `scroller_offset`.
    pub const fn content_offset(self, scroller_offset: f64) -> f64 {
        match self {
            Self::Scrolls | Self::NotYetMoved { .. } => scroller_offset,
            Self::Began { .. } | Self::GoesOn { .. } | Self::LetGo { .. } => {
                scroller_offset.max(0.0)
            }
        }
    }
}
