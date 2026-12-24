/// The whole of something, counted in ten-thousandths.
pub const WHOLE_SHARE: u32 = 10_000;

/// The number `share` ten-thousandths of the way from `from` to `to`, to the nearest whole number with halves rounded
/// up. A share past the whole counts as the whole.
#[must_use]
pub fn share_of_the_way(from: u64, to: u64, share: u32) -> u64 {
    let whole = u64::from(WHOLE_SHARE);
    (share_of_the_way_in_ten_thousandths(from, to, share) + whole / 2) / whole
}

/// The number [`share_of_the_way`] rounds, in ten-thousandths and exact, for arithmetic that goes on from it and rounds
/// once at its end.
#[must_use]
pub fn share_of_the_way_in_ten_thousandths(from: u64, to: u64, share: u32) -> u64 {
    let share = share.min(WHOLE_SHARE);
    from * u64::from(WHOLE_SHARE - share) + to * u64::from(share)
}
