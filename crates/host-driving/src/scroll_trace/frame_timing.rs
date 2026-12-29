use super::trace_entries::ScrollTraceEntry;

const LATE_BY_REFRESHES_WHEN_ONE_IS_MISSED: f64 = 2.0 / 3.0;

pub fn refreshes_missed(gap_ms: f64, interval_ms: f64) -> usize {
    let mut missed = 0;
    let mut left_ms = gap_ms - interval_ms;
    while interval_ms > 0.0 && left_ms > interval_ms * LATE_BY_REFRESHES_WHEN_ONE_IS_MISSED {
        missed += 1;
        left_ms -= interval_ms;
    }
    missed
}

pub struct RefreshGrid {
    pub interval_ms: f64,
    times_ms: Vec<f64>,
}

impl RefreshGrid {
    pub fn of(entries: &[ScrollTraceEntry]) -> Self {
        let reported: Vec<(f64, f64)> = entries
            .iter()
            .filter_map(|entry| match *entry {
                ScrollTraceEntry::Refresh { at_ms, interval_ms } => Some((at_ms, interval_ms)),
                _ => None,
            })
            .collect();
        let mut intervals: Vec<f64> = reported.iter().map(|(_, interval)| *interval).collect();
        intervals.sort_by(f64::total_cmp);
        let interval_ms = intervals.get(intervals.len() / 2).copied().unwrap_or(0.0);
        let mut times_ms = Vec::new();
        for (at_ms, _) in reported {
            if let Some(&last) = times_ms.last() {
                let mut filled: f64 = last;
                for _ in 0..refreshes_missed(at_ms - last, interval_ms) {
                    filled += interval_ms;
                    times_ms.push(filled);
                }
            }
            times_ms.push(at_ms);
        }
        Self {
            interval_ms,
            times_ms,
        }
    }

    fn first_at_or_after(&self, at_ms: f64) -> Option<usize> {
        let index = self.times_ms.partition_point(|time| *time < at_ms);
        (index < self.times_ms.len()).then_some(index)
    }
}

#[derive(Default)]
pub struct FrameTiming {
    pub frames: usize,
    pub frames_after_input: usize,
    pub late_frames: usize,
    pub refreshes_missed: usize,
}

impl FrameTiming {
    pub fn of(entries: &[ScrollTraceEntry], refreshes: &RefreshGrid) -> Self {
        let mut timing = Self::default();
        let app_draws = entries
            .iter()
            .any(|entry| matches!(entry, ScrollTraceEntry::FrameDrawn { .. }));
        let mut shown_offset = None;
        let mut drawn_since_commit = false;
        let mut next_frame_kept = false;
        let mut earliest_input_since_frame: Option<f64> = None;
        for entry in entries {
            if entry.is_input() {
                earliest_input_since_frame.get_or_insert_with(|| entry.at_ms());
            }
            match *entry {
                ScrollTraceEntry::FrameContents { kept, .. } => next_frame_kept = kept,
                ScrollTraceEntry::FrameDrawn { .. } => {
                    drawn_since_commit |= !std::mem::take(&mut next_frame_kept);
                }
                _ => {}
            }
            let ScrollTraceEntry::Committed {
                at_ms,
                scroller_offset,
                ..
            } = *entry
            else {
                continue;
            };
            let moved = shown_offset.replace(scroller_offset) != Some(scroller_offset);
            let shows_something_new = if app_draws {
                drawn_since_commit
            } else {
                moved || drawn_since_commit
            };
            if !shows_something_new {
                continue;
            }
            drawn_since_commit = false;
            timing.frames += 1;
            let Some(input_ms) = earliest_input_since_frame.take() else {
                continue;
            };
            let (Some(due), Some(shown)) = (
                refreshes.first_at_or_after(input_ms),
                refreshes.first_at_or_after(at_ms),
            ) else {
                continue;
            };
            timing.frames_after_input += 1;
            if shown > due {
                timing.late_frames += 1;
                timing.refreshes_missed += shown - due;
            }
        }
        timing
    }
}

#[derive(Default)]
pub struct ReportedFrames {
    pub frames_reported: usize,
    pub frames_without_items: usize,
    pub kept_frames: usize,
    pub bounce_drawn_apart: Option<f64>,
}

impl ReportedFrames {
    pub fn of(entries: &[ScrollTraceEntry]) -> Self {
        let mut summary = Self::default();
        let mut scroller_offset = 0.0;
        let mut end = None;
        for entry in entries {
            match *entry {
                ScrollTraceEntry::ScrollerExtent {
                    extent,
                    visible_height,
                    ..
                } => end = Some((extent - visible_height).max(0.0)),
                ScrollTraceEntry::ScrollerMoved {
                    scroller_offset: moved_to,
                    ..
                } => scroller_offset = moved_to,
                ScrollTraceEntry::FrameContents {
                    drawn_items,
                    bounce,
                    kept,
                    ..
                } => {
                    summary.frames_reported += 1;
                    summary.frames_without_items += usize::from(drawn_items == 0);
                    summary.kept_frames += usize::from(kept);
                    if !kept {
                        let past_an_end = if scroller_offset < 0.0 {
                            scroller_offset
                        } else {
                            end.map_or(0.0, |end| (scroller_offset - end).max(0.0))
                        };
                        let apart = (f64::from(bounce) - past_an_end).abs();
                        summary.bounce_drawn_apart = Some(
                            summary
                                .bounce_drawn_apart
                                .map_or(apart, |most| most.max(apart)),
                        );
                    }
                }
                _ => {}
            }
        }
        summary
    }
}
