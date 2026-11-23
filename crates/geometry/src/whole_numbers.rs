use crate::pixels::whole_pixels_nearest;

/// The opacity nearest to `value`, a number from 0, see-through, to 255, opaque, with halves rounded up and anything
/// outside that range or not a number held to its nearest end.
#[must_use]
pub fn opacity_nearest(value: f64) -> u8 {
    if value.is_nan() {
        return 0;
    }
    u8::try_from(whole_pixels_nearest(value.clamp(0.0, 255.0))).unwrap_or(u8::MAX)
}

/// The whole count nearest to `number`, such as a number of rows, with halves rounded up and anything below zero or
/// not a number counted as none.
#[must_use]
pub fn whole_count_nearest(number: f64) -> usize {
    if number <= 0.0 || number.is_nan() {
        return 0;
    }
    usize::try_from(whole_pixels_nearest(number)).unwrap_or(0)
}
