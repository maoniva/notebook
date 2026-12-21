use geometry::{pixels_from_whole_i64, whole_pixels_nearest};

const CATCH_DISTANCE: f32 = 4.0;

/// The amounts a [`crate::slider`] offers: whole numbers in the unit its user chooses, such as pixels or
/// ten-thousandths.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SliderAmounts {
    /// The amount at the leading end.
    pub least: i64,
    /// The amount at the trailing end.
    pub most: i64,
    /// How far apart two amounts offered are, counted from the least; a last step past the most ends at it.
    pub step: i64,
    /// The amount a drag is caught at and a double-click or double tap puts back, which need not be a whole number of
    /// steps from the least.
    pub default: i64,
}

impl SliderAmounts {
    pub(super) const fn are_in_order(&self) -> bool {
        self.least < self.most
            && self.step > 0
            && self.least <= self.default
            && self.default <= self.most
    }

    /// How far along a bar `width` wide `amount` lies.
    pub(super) fn place_of(&self, amount: i64, width: f32) -> f32 {
        let along = amount.clamp(self.least, self.most) - self.least;
        width * pixels_from_whole_i64(along) / pixels_from_whole_i64(self.most - self.least)
    }

    /// The amount offered nearest to `place` along a bar `width` wide: an end at it or past it, and the default
    /// within a few pixels of it.
    pub(super) fn amount_at(&self, place: f32, width: f32) -> i64 {
        if place <= 0.0 {
            return self.least;
        }
        if place >= width {
            return self.most;
        }
        if (place - self.place_of(self.default, width)).abs() <= CATCH_DISTANCE {
            return self.default;
        }
        let steps_across =
            pixels_from_whole_i64(self.most - self.least) / pixels_from_whole_i64(self.step);
        let steps = whole_pixels_nearest(f64::from(place / width * steps_across));
        (self.least + i64::from(steps) * self.step).min(self.most)
    }

    /// The amount `steps` steps up from `amount`, or down for a count below zero, kept within the ends. One step that
    /// would pass the default stops at it.
    pub(super) fn stepped(&self, amount: i64, steps: i64) -> i64 {
        let to = (amount + steps * self.step).clamp(self.least, self.most);
        let passes_default = (amount.min(to) + 1..amount.max(to)).contains(&self.default);
        if steps.abs() == 1 && passes_default {
            self.default
        } else {
            to
        }
    }
}
