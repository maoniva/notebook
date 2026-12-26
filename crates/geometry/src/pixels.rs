use crate::Scale;

/// The largest whole number of pixels, either side of zero, that an `f32` holds exactly: 2 to the 24th.
pub const LARGEST_EXACT_WHOLE_PIXELS: i32 = 1 << 24;

const F32_SIGNIFICAND_BITS: i32 = 23;
const F64_SIGNIFICAND_BITS: u32 = 52;
const F64_EXPONENT_BIAS: i32 = 1023;
const F64_WHOSE_LAST_BITS_ARE_A_WHOLE_NUMBER: f64 = f64::from_bits(0x4338_0000_0000_0000);

/// The length of `whole` pixels, which is exact within [`LARGEST_EXACT_WHOLE_PIXELS`] either side of zero.
#[must_use]
pub fn pixels_from_whole(whole: i32) -> f32 {
    let high = i16::try_from(whole >> 16).unwrap_or_default();
    let low = u16::try_from(whole & 0xffff).unwrap_or_default();
    f32::from(high).mul_add(65_536.0, f32::from(low))
}

/// The length of `whole` pixels counted from zero, which is exact up to [`LARGEST_EXACT_WHOLE_PIXELS`].
#[must_use]
pub fn pixels_from_whole_u32(whole: u32) -> f32 {
    pixels_from_whole_counted_from_zero(whole)
}

/// The length of `whole` pixels counted in memory, such as an image's columns, which is exact up to
/// [`LARGEST_EXACT_WHOLE_PIXELS`].
#[must_use]
pub fn pixels_from_whole_usize(whole: usize) -> f32 {
    pixels_from_whole_counted_from_zero(whole)
}

/// The length of `whole` pixels, which may lie far either side of zero.
///
/// It suits a distance on screen worked out from distances in a notebook view. It is exact within
/// [`LARGEST_EXACT_WHOLE_PIXELS`] either side of zero, and kept within `i32` beyond.
#[must_use]
pub fn pixels_from_whole_i64(whole: i64) -> f32 {
    let kept = whole.clamp(i64::from(i32::MIN), i64::from(i32::MAX));
    pixels_from_whole(i32::try_from(kept).unwrap_or_default())
}

/// The largest whole number of pixels no longer than `length`, kept within [`LARGEST_EXACT_WHOLE_PIXELS`] either
/// side of zero. A length that is not a number gives 0.
#[must_use]
pub fn whole_pixels_at_most(length: f32) -> i32 {
    whole_at_most(f64::from(length))
}

/// The smallest whole number of pixels no shorter than `length`, either side of zero, kept within
/// [`LARGEST_EXACT_WHOLE_PIXELS`] either side of zero. A length that is not a number gives 0.
#[must_use]
pub fn whole_pixels_at_least(length: f32) -> i32 {
    -whole_pixels_at_most(-length)
}

/// The whole number of pixels in `length`, dropping any fraction towards zero.
#[must_use]
pub fn whole_pixels_toward_zero(length: f32) -> i32 {
    let floor = whole_pixels_at_most(length.abs());
    if length < 0.0 { -floor } else { floor }
}

/// The fewest whole pixels that cover `length`, or 0 for a length below zero.
#[must_use]
pub fn whole_pixels_covering(length: f32) -> u32 {
    let floor = whole_pixels_at_most(length);
    let covering = if pixels_from_whole(floor) < length {
        floor + 1
    } else {
        floor
    };
    u32::try_from(covering).unwrap_or(0)
}

/// A whole number of pixels as a `u16`, such as a frame's size in device pixels, kept at most `u16::MAX`.
#[must_use]
pub fn whole_pixels_u16(whole: u32) -> u16 {
    u16::try_from(whole).unwrap_or(u16::MAX)
}

/// The whole number of pixels nearest to a length measured as an `f64`, with halves rounded away from zero.
///
/// It suits a platform's points or device pixels, and is kept within [`LARGEST_EXACT_WHOLE_PIXELS`] either side of
/// zero.
#[must_use]
pub fn whole_pixels_nearest(length: f64) -> i32 {
    whole_pixels_toward_zero(pixels_from_f64(length.round()))
}

/// How far `minuend` is past `subtrahend`, two distances in whole pixels, below zero when it is short of it, kept
/// within `i64`.
#[must_use]
pub fn whole_pixels_difference(minuend: u64, subtrahend: u64) -> i64 {
    if minuend >= subtrahend {
        i64::try_from(minuend - subtrahend).unwrap_or(i64::MAX)
    } else {
        i64::try_from(subtrahend - minuend).map_or(i64::MIN, |difference| -difference)
    }
}

/// The length in pixels of `device` device pixels, such as a platform reports a pointer's place or a window's size
/// in, at `scale_factor` device pixels to a pixel.
#[must_use]
pub fn pixels_from_device(device: f64, scale_factor: f64) -> f32 {
    pixels_from_f64(device / scale_factor)
}

/// The length nearest to `length` pixels that is a whole number of device pixels at `scale`.
///
/// An edge drawn there falls between device pixels. A length exactly halfway between two such lengths takes the one
/// further from zero. At a scale not above zero it is `length` itself.
#[must_use]
pub fn pixels_on_whole_device_pixels(length: f32, scale: Scale) -> f32 {
    if scale.0 > 0.0 {
        (length * scale.0).round() / scale.0
    } else {
        length
    }
}

/// The fewest whole device pixels that cover `length` pixels at `scale` device pixels to a pixel.
#[must_use]
pub fn device_pixels_covering(length: f32, scale: f32) -> u32 {
    whole_pixels_covering(length * scale)
}

/// A whole number of pixels counted from zero as an `f64`, as a platform's scroller takes it, kept at most
/// `u32::MAX`.
#[must_use]
pub fn whole_pixels_as_f64(whole: u64) -> f64 {
    f64::from(u32::try_from(whole).unwrap_or(u32::MAX))
}

/// A whole number of pixels either side of zero as an `f64`, kept within `i32`.
#[must_use]
pub fn whole_pixels_i64_as_f64(whole: i64) -> f64 {
    let kept = whole.clamp(i64::from(i32::MIN), i64::from(i32::MAX));
    f64::from(i32::try_from(kept).unwrap_or_default())
}

/// The largest whole number of pixels no longer than `length`, counted from zero: 0 for a length below zero.
#[must_use]
pub fn whole_pixels_at_most_from_zero(length: f32) -> u64 {
    u64::try_from(whole_pixels_at_most(length)).unwrap_or(0)
}

/// The `f32` nearest to a length measured as an `f64`, such as a platform's logical pixels. A length too small for
/// an `f32` to hold at full precision gives 0.
#[must_use]
pub fn pixels_from_f64(length: f64) -> f32 {
    if length.is_nan() {
        return f32::NAN;
    }
    let size = length.abs();
    let nearest_size = if size > f64::from(f32::MAX) {
        f32::INFINITY
    } else if size < f64::from(f32::MIN_POSITIVE) {
        0.0
    } else {
        nearest_f32_of_positive(size)
    };
    if length < 0.0 {
        -nearest_size
    } else {
        nearest_size
    }
}

fn pixels_from_whole_counted_from_zero(whole: impl TryInto<i32>) -> f32 {
    pixels_from_whole(whole.try_into().unwrap_or(i32::MAX))
}

fn nearest_f32_of_positive(size: f64) -> f32 {
    let biased_exponent =
        i32::try_from((size.to_bits() >> F64_SIGNIFICAND_BITS) & 0x7ff).unwrap_or(0);
    let shift = F32_SIGNIFICAND_BITS - (biased_exponent - F64_EXPONENT_BIAS);
    let significand = whole_at_most((size * 2.0_f64.powi(shift)).round());
    pixels_from_whole(significand) * 2.0_f32.powi(-shift)
}

fn whole_at_most(length: f64) -> i32 {
    if length.is_nan() {
        return 0;
    }
    let (low, high) = (-LARGEST_EXACT_WHOLE_PIXELS, LARGEST_EXACT_WHOLE_PIXELS);
    if !(f64::from(low)..f64::from(high)).contains(&length) {
        return if length >= f64::from(high) { high } else { low };
    }
    let whole_as_bits = (length.floor() + F64_WHOSE_LAST_BITS_ARE_A_WHOLE_NUMBER)
        .to_bits()
        .wrapping_sub(F64_WHOSE_LAST_BITS_ARE_A_WHOLE_NUMBER.to_bits());
    i32::try_from(whole_as_bits.cast_signed()).unwrap_or_default()
}
