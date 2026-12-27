use host_contract::{HostTime, ScrollerMotion};

use super::axis::AlongAxis;
use super::{KitScroller, KitScrollerPlace};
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

    pub(super) fn let_go_of_end_once_settled(&mut self, time: HostTime) {
        let offset = self.offset;
        let settled = self.motion == ScrollerMotion::Settled;
        let Some(held) = self.end_held.as_mut() else {
            return;
        };
        if !settled {
            held.easing = None;
        } else if held.easing.is_none() {
            let from = held.farthest_offset.min(offset);
            held.easing = Some(Eased::still_easing(from, EASE_TO_OWN_END));
            self.ease_to_own_end(time);
        }
    }

    pub(super) fn ease_to_own_end(&mut self, time: HostTime) {
        let own = self.own_farthest_offset();
        let Some(held) = self.end_held.as_mut() else {
            return;
        };
        let Some(easing) = held.easing.as_mut() else {
            return;
        };
        if easing.goal().total_cmp(&own).is_ne() {
            easing.head_for(own, time);
        }
        held.farthest_offset = easing.value(time);
        if easing.is_still(time) || held.farthest_offset <= own {
            self.end_held = None;
        } else {
            self.frame_wanted = true;
        }
        self.keep_offset_within_ends_at_rest();
    }

    pub(super) fn extent(&self, place: KitScrollerPlace) -> f64 {
        self.end_held.map_or(place.content_length, |held| {
            let length = f64::from(self.axis.of_size(place.region.size));
            place.content_length.max(held.farthest_offset + length)
        })
    }

    fn own_farthest_offset(&self) -> f64 {
        self.place.map_or(0.0, |place| {
            self.farthest_offset_in(place.region.size, place.content_length)
        })
    }
}
