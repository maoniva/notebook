/// The whole of something, counted in ten-thousandths.
pub const WHOLE_SHARE: u32 = 10_000;

/// The number `share` ten-thousandths of the way from `from` to `to`, to the nearest whole number with halves rounded
/// up. A share past the whole counts as the whole.
#[must_use]
pub fn share_of_the_way(from: u64, to: u64, share: u32) -> u64 {
    let whole = u64::from(WHOLE_SHARE);
    let share = u64::from(share.min(WHOLE_SHARE));
    (from * (whole - share) + to * share + whole / 2) / whole
}
