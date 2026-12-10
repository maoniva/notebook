/// How far a count may grow past its baseline before `cargo xtask instruction-counts` fails, in hundredths of a
/// percent: 100 is 1%. This constant and [`SHRINK_ALLOWED_HUNDREDTHS_OF_A_PERCENT`] are the gate's rule, and
/// `docs/speed-measurements.md`, "Instruction counts on the test host", holds the noise they were set above.
pub const GROWTH_ALLOWED_HUNDREDTHS_OF_A_PERCENT: i128 = 100;

/// How far a count may shrink under its baseline before the check fails and asks for the baseline to be lowered, so
/// that the room a shrink leaves is not taken by a later growth, in hundredths of a percent: 100 is 1%.
pub const SHRINK_ALLOWED_HUNDREDTHS_OF_A_PERCENT: i128 = 100;

const HUNDREDTHS_IN_THE_WHOLE: i128 = 10_000;

/// How a count stands against its baseline.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Standing {
    /// Within the allowance either way.
    Within,
    /// Grown past [`GROWTH_ALLOWED_HUNDREDTHS_OF_A_PERCENT`].
    Grown,
    /// Shrunk past [`SHRINK_ALLOWED_HUNDREDTHS_OF_A_PERCENT`].
    Shrunk,
}

/// How `count` stands against `baseline`.
pub fn standing(baseline: u64, count: u64) -> Standing {
    let change = (i128::from(count) - i128::from(baseline)) * HUNDREDTHS_IN_THE_WHOLE;
    let whole = i128::from(baseline);
    if change > GROWTH_ALLOWED_HUNDREDTHS_OF_A_PERCENT * whole {
        Standing::Grown
    } else if -change > SHRINK_ALLOWED_HUNDREDTHS_OF_A_PERCENT * whole {
        Standing::Shrunk
    } else {
        Standing::Within
    }
}

/// The change from `baseline` to `count` as a percentage with two decimals and its sign, such as `+0.83%`.
pub fn change_words(baseline: u64, count: u64) -> String {
    let sign = if count < baseline { '-' } else { '+' };
    format!(
        "{sign}{}",
        percentage_words(change_hundredths(baseline, count))
    )
}

/// How far `count` is from `baseline`, either way, in hundredths of a percent of the baseline, rounded.
pub fn change_hundredths(baseline: u64, count: u64) -> u128 {
    let whole = u128::from(baseline.max(1));
    (u128::from(baseline.abs_diff(count)) * 2 * HUNDREDTHS_IN_THE_WHOLE.unsigned_abs() + whole)
        / (2 * whole)
}

/// A share in hundredths of a percent as a percentage with two decimals, such as `0.83%`.
pub fn percentage_words(hundredths: u128) -> String {
    format!("{}.{:02}%", hundredths / 100, hundredths % 100)
}
