use geometry::Size;
use host_contract::{HostTime, ScrollerMotion};

use super::KitScroller;
use super::axis::AlongAxis;
use crate::{Ease, Eased, Easing};

const EASE_TO_OWN_END: Ease = Ease {
    millis: 250,
    easing: Easing::CubicOut,
};

/// The farthest offset of a scroller whose content got too short for it under a drag or a momentum, and its way to the
/// content's own farthest offset once that motion has ended.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EndHeld {
    pub farthest_offset: f64,
    easing: Option<Eased>,
}

impl KitScroller {
    pub(super) fn hold_end_under_motion(&mut self, farthest_before: f64) {
        let own = self.own_farthest_offset();
        let moves = matches!(
            self.motion,
            ScrollerMotion::Dragging | ScrollerMotion::Decelerating
        );
        if self.holds_end_under_motion
            && self.end_held.is_none()
            && moves
            && self.offset > own
            && farthest_before > own
        {
            self.end_held = Some(EndHeld {
                farthest_offset: farthest_before,
                easing: None,
            });
        }
    }

    pub(super) fn ease_to_own_end_once_settled(&mut self, time: HostTime) {
        let own = self.own_farthest_offset();
        let at_rest = self.held_end_is_at_rest();
        let Some(held) = self.end_held.as_mut() else {
            return;
        };
        if !at_rest {
            held.easing = None;
            return;
        }
        let from = held.farthest_offset.min(self.offset);
        let easing = held
            .easing
            .get_or_insert_with(|| Eased::still_easing(from, EASE_TO_OWN_END));
        if easing.goal().total_cmp(&own).is_ne() {
            easing.head_for(own, time);
        }
        held.farthest_offset = easing.value(time);
        if easing.is_still(time) || held.farthest_offset <= own {
            self.end_held = None;
        }
        self.keep_offset_within_ends_at_rest();
    }

    pub(super) fn held_end_is_at_rest(&self) -> bool {
        self.end_held.is_some() && self.motion == ScrollerMotion::Settled
    }

    pub(super) fn extent_with_end_held(&self, region: Size, content_length: f64) -> f64 {
        self.end_held.map_or(content_length, |held| {
            content_length.max(held.farthest_offset + f64::from(self.axis.of_size(region)))
        })
    }

    fn own_farthest_offset(&self) -> f64 {
        self.place.map_or(0.0, |place| {
            self.farthest_offset_in(place.region.size, place.content_length)
        })
    }
}
