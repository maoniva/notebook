use host_contract::ScrollerMotion;

/// A finger's pull of the notebook view past its end, which arms the new note action, followed from the moves of
/// the scroller a host owns.
///
/// While the finger drags, the pull arms once it is at least the arming distance past the end, and disarms when it
/// comes back inside it. The first move in another motion is the finger letting go, which ends the pull.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NewNotePull {
    distance: u32,
    armed: bool,
}

/// What a move of the scroller did to a [`NewNotePull`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PullChange {
    /// The pull reached the arming distance.
    Armed,
    /// The pull came back inside the arming distance.
    Disarmed,
    /// The finger let go while the pull was armed, so the new note action runs.
    LetGoArmed,
}

impl NewNotePull {
    /// Follows a move of the scroller to `distance_past_end` whole pixels past the notebook view's end, 0 when it is
    /// not past the end, in `motion`, and says what changed.
    pub const fn follow(
        &mut self,
        distance_past_end: u32,
        motion: ScrollerMotion,
        arming_distance: u32,
    ) -> Option<PullChange> {
        let was_armed = self.armed;
        if !matches!(motion, ScrollerMotion::Dragging) {
            *self = Self {
                distance: 0,
                armed: false,
            };
            return if was_armed {
                Some(PullChange::LetGoArmed)
            } else {
                None
            };
        }
        self.distance = distance_past_end;
        self.armed = distance_past_end >= arming_distance;
        match (was_armed, self.armed) {
            (false, true) => Some(PullChange::Armed),
            (true, false) => Some(PullChange::Disarmed),
            _ => None,
        }
    }

    /// How far past the end the finger pulls, in whole pixels, or 0 when it is not pulling.
    #[must_use]
    pub const fn distance(&self) -> u32 {
        self.distance
    }

    /// Whether letting go now would run the new note action.
    #[must_use]
    pub const fn is_armed(&self) -> bool {
        self.armed
    }
}
