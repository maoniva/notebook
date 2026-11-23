use host_contract::HostTime;

use super::List;
use crate::{Ease, Eased, Easing};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Glide {
    row: usize,
    share_of_pitch_below: Eased,
    share_below_at_last_advance: f64,
}

impl List {
    /// Glides `row` into its place from one row's pitch below it, faded in as it comes, over
    /// [`crate::Theme::list_reveal_millis`], as a row just added to the list does.
    pub const fn glide_in(&mut self, row: usize, time: HostTime) {
        let ease = Ease {
            millis: self.theme.list_reveal_millis,
            easing: Easing::CubicOut,
        };
        self.glide = Some(Glide {
            row,
            share_of_pitch_below: Eased::start(1.0, 0.0, time, ease),
            share_below_at_last_advance: 1.0,
        });
    }

    pub(super) fn advance_glide(&mut self, time: HostTime) {
        if let Some(glide) = self.glide.as_mut() {
            glide.share_below_at_last_advance = glide.share_of_pitch_below.value(time);
            if glide.share_of_pitch_below.is_still(time) {
                self.glide = None;
            }
        }
    }

    pub(super) fn glide_is_still(&self, time: HostTime) -> bool {
        self.glide
            .is_none_or(|glide| glide.share_of_pitch_below.is_still(time))
    }

    pub(super) fn glide_below(&self, row: usize) -> f64 {
        self.glide
            .filter(|glide| glide.row == row)
            .map_or(0.0, |glide| glide.share_below_at_last_advance)
    }
}
