use super::frame_timing::{FrameTiming, RefreshGrid};
use super::trace_entries::{ScrollTrace, ScrollTraceEntry};

/// The Mac's two budgets for a frame, which `cargo xtask speed-budget` prints from `xtask/src/speed_budgets.rs`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MacFrameBudgets {
    /// The share of frames whose drawing must be within [`Self::drawing_within_ms`].
    pub drawing_share: f64,
    /// The time a frame's drawing, the main thread and the graphics card together, must be within.
    pub drawing_within_ms: f64,
    /// The largest share of the refreshes that wanted a frame that may get none.
    pub refreshes_without_a_frame_share: f64,
}

/// What one trace shows against the Mac's budgets for a frame.
#[derive(Clone, Debug, PartialEq)]
pub struct FrameBudgetReport {
    /// The frames the graphics card finished.
    pub frames_finished: usize,
    /// The frames presented whose finishing was never reported, each counted as slower than any frame finished.
    pub frames_lost: usize,
    /// The drawing time the budget's share of the frames is within, by the nearest rank, or 0 with no frame.
    pub drawing_ms_at_share: f64,
    /// The slowest frame's drawing, or 0 with no frame.
    pub slowest_drawing_ms: f64,
    /// The refreshes that wanted a frame: from the first after an input to the one its frame reached.
    pub refreshes_wanting_a_frame: usize,
    /// Of those, the refreshes that got no frame.
    pub refreshes_without_a_frame: usize,
    /// Whether the drawing is within its budget.
    pub drawing_within_budget: bool,
    /// Whether the refreshes without a frame are within their budget.
    pub refreshes_within_budget: bool,
}

/// Holds the frames of one trace to the Mac's budgets for a frame.
#[must_use]
pub fn hold_to_frame_budgets(trace: &ScrollTrace, budgets: MacFrameBudgets) -> FrameBudgetReport {
    let mut entries = trace.entries.clone();
    entries.sort_by(|a, b| a.at_ms().total_cmp(&b.at_ms()));
    let timing = FrameTiming::of(&entries, &RefreshGrid::of(&entries));
    let mut drawing: Vec<f64> = entries
        .iter()
        .filter_map(|entry| match *entry {
            ScrollTraceEntry::FrameFinished { drawing_ms, .. } => Some(drawing_ms),
            _ => None,
        })
        .collect();
    let frames_finished = drawing.len();
    let frames_lost: usize = entries
        .iter()
        .filter_map(|entry| match *entry {
            ScrollTraceEntry::FramesLost { count, .. } => usize::try_from(count).ok(),
            _ => None,
        })
        .sum();
    drawing.extend(std::iter::repeat_n(f64::INFINITY, frames_lost));
    drawing.sort_by(f64::total_cmp);
    let drawing_ms_at_share = at_rank(&drawing, budgets.drawing_share);
    let refreshes_wanting_a_frame = timing.frames_after_input + timing.refreshes_missed;
    let refreshes_without_a_frame = timing.refreshes_missed;
    FrameBudgetReport {
        frames_finished,
        frames_lost,
        drawing_ms_at_share,
        slowest_drawing_ms: drawing[..frames_finished]
            .iter()
            .copied()
            .filter(|drawn| drawn.is_finite())
            .fold(0.0, f64::max),
        refreshes_wanting_a_frame,
        refreshes_without_a_frame,
        drawing_within_budget: !drawing.is_empty()
            && drawing_ms_at_share <= budgets.drawing_within_ms,
        refreshes_within_budget: refreshes_wanting_a_frame > 0
            && whole(refreshes_without_a_frame)
                <= budgets.refreshes_without_a_frame_share * whole(refreshes_wanting_a_frame),
    }
}

fn at_rank(sorted: &[f64], share: f64) -> f64 {
    let ranks = sorted.len();
    let rank = (1..=ranks)
        .find(|&rank| whole(rank) >= share * whole(ranks))
        .unwrap_or(ranks);
    rank.checked_sub(1)
        .and_then(|index| sorted.get(index))
        .copied()
        .unwrap_or(0.0)
}

fn whole(count: usize) -> f64 {
    u32::try_from(count).map_or_else(|_| f64::from(u32::MAX), f64::from)
}
