/// How far a count may grow past its baseline before `cargo xtask instruction-counts` fails, in hundredths of a
/// percent: 100 is 1%. A count may shrink by any amount. `docs/speed-measurements.md`, "Instruction counts on the
/// test host", holds the noise this was set above.
pub const GROWTH_ALLOWED_HUNDREDTHS_OF_A_PERCENT: u128 = 100;

const HUNDREDTHS_IN_THE_WHOLE: u128 = 10_000;

/// How far one change may grow a count past the count its base measured, in hundredths of a percent. Above the
/// noise of a count on GitHub's runner, which put the same code 0.18% apart in two runs on 26 December 2026 (#932),
/// and under [`GROWTH_ALLOWED_HUNDREDTHS_OF_A_PERCENT`], so a spec's changes can add up to the baseline's allowance
/// only over several of them. `docs/adr/0025-a-change-is-held-to-its-bases-instruction-counts.md` says why.
pub const GROWTH_ALLOWED_IN_A_CHANGE_HUNDREDTHS_OF_A_PERCENT: u128 = 50;

/// How far a merge may leave a count past the count of the commit before it, in hundredths of a percent. Its pull
/// request was held to [`GROWTH_ALLOWED_IN_A_CHANGE_HUNDREDTHS_OF_A_PERCENT`]; the merge is a second count of it, with
/// the noise of one and whatever merged in between, so it is allowed twice as much.
pub const GROWTH_ALLOWED_AFTER_A_MERGE_HUNDREDTHS_OF_A_PERCENT: u128 = 100;

/// Whether `count` is over `baseline` by more than [`GROWTH_ALLOWED_HUNDREDTHS_OF_A_PERCENT`], which fails.
pub fn grew_past_the_allowance(baseline: u64, count: u64) -> bool {
    count > baseline && moved_past(baseline, count, GROWTH_ALLOWED_HUNDREDTHS_OF_A_PERCENT)
}

/// Whether `count` is over the count its base measured by more than
/// [`GROWTH_ALLOWED_IN_A_CHANGE_HUNDREDTHS_OF_A_PERCENT`].
pub fn grew_past_a_changes_allowance(base: u64, count: u64) -> bool {
    count > base && moved_past_a_changes_allowance(base, count)
}

/// Whether `count` is over the count of the commit before a merge by more than
/// [`GROWTH_ALLOWED_AFTER_A_MERGE_HUNDREDTHS_OF_A_PERCENT`].
pub fn grew_past_a_merges_allowance(base: u64, count: u64) -> bool {
    count > base
        && moved_past(
            base,
            count,
            GROWTH_ALLOWED_AFTER_A_MERGE_HUNDREDTHS_OF_A_PERCENT,
        )
}

/// Whether `count` is over or under the count its base measured by more than
/// [`GROWTH_ALLOWED_IN_A_CHANGE_HUNDREDTHS_OF_A_PERCENT`].
pub fn moved_past_a_changes_allowance(base: u64, count: u64) -> bool {
    moved_past(
        base,
        count,
        GROWTH_ALLOWED_IN_A_CHANGE_HUNDREDTHS_OF_A_PERCENT,
    )
}

/// Whether `count` is over or under `baseline` by more than [`GROWTH_ALLOWED_HUNDREDTHS_OF_A_PERCENT`], which
/// it is counted again for, and `--write` sets the baseline again for.
pub fn moved_past_the_allowance(baseline: u64, count: u64) -> bool {
    moved_past(baseline, count, GROWTH_ALLOWED_HUNDREDTHS_OF_A_PERCENT)
}

fn moved_past(from: u64, count: u64, allowed_hundredths: u128) -> bool {
    u128::from(from.abs_diff(count)) * HUNDREDTHS_IN_THE_WHOLE
        > allowed_hundredths * u128::from(from)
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
    (u128::from(baseline.abs_diff(count)) * 2 * HUNDREDTHS_IN_THE_WHOLE + whole) / (2 * whole)
}

/// A share in hundredths of a percent as a percentage with two decimals, such as `0.83%`.
pub fn percentage_words(hundredths: u128) -> String {
    format!("{}.{:02}%", hundredths / 100, hundredths % 100)
}
