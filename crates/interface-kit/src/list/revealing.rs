use host_contract::{HostTime, ScrollerMove};

use super::{List, rows_as_f64};
use crate::{Ease, Eased, Easing};

impl List {
    /// Scrolls so that `row` shows whole between the room kept clear, as little as it must, over
    /// [`Theme::list_reveal_millis`]. A row that already shows whole moves nothing.
    pub fn reveal(&mut self, row: usize, time: HostTime) {
        let Some(target) = self.offset_revealing(row) else {
            return;
        };
        let from = self
            .reveal
            .map_or_else(|| self.scroll.offset(), |reveal| reveal.value(time));
        let ease = Ease {
            millis: self.theme.list_reveal_millis,
            easing: Easing::CubicOut,
        };
        self.reveal = Some(Eased::start(from, target, time, ease));
    }

    /// Scrolls so that `row` shows whole between the room kept clear, as little as it must, at once.
    pub fn reveal_at_once(&mut self, row: usize) {
        self.reveal = None;
        if let Some(offset) = self.offset_revealing(row) {
            self.scroll.move_to(offset, ScrollerMove::Jump);
            self.keep_rows_wanted();
        }
    }

    /// Whether a reveal is under way.
    #[must_use]
    pub const fn is_revealing(&self) -> bool {
        self.reveal.is_some()
    }

    pub(super) fn offset_revealing(&self, row: usize) -> Option<f64> {
        let place = self.place?;
        if row >= place.row_count {
            return None;
        }
        let top =
            rows_as_f64(row).mul_add(f64::from(self.row_pitch()), f64::from(place.room_above));
        let bottom = top + f64::from(self.theme.sizes.list_row_height);
        let offset = self
            .reveal
            .map_or_else(|| self.scroll.offset(), |reveal| reveal.goal());
        let height = f64::from(place.region.size.height);
        let band_top = offset + f64::from(place.room_above);
        let band_bottom = offset + height - f64::from(place.room_below);
        let target = if top < band_top {
            top - f64::from(place.room_above)
        } else if bottom > band_bottom {
            bottom - height + f64::from(place.room_below)
        } else {
            return None;
        };
        let farthest = (self.content_length() - height).max(0.0);
        Some(target.clamp(0.0, farthest))
    }
}
