use std::fmt;

use super::scroll_trace::{ScrollTrace, ScrollTraceEntry};

const SAME_OFFSET_WITHIN: f64 = 1.0;
const A_BOUNCE_AT_LEAST: f64 = 1.0;
const SAME_BOUNCE_WITHIN: f64 = 4.0;
const SAME_KNOB_LAG_WITHIN: f64 = 0.01;
const GAP_IN_REFRESHES: f64 = 1.5;
const SAME_BOUNCE_DRAWN_WITHIN: f64 = 1.0;

/// The Mac budget for frames late after input in a scroll, as a number of frames beyond the native view's.
///
/// That many more of the app's frames may be late for the display's refresh than `NSTextView`'s under the same scroll
/// in the same run (`docs/architecture.md`).
pub const LATE_FRAMES_BEYOND_THE_NATIVE_VIEW: usize = 1;

/// What one scroll trace shows: how the scroll view moved, how far it went past each end, and how its frames met
/// the display's refreshes.
#[derive(Clone, Debug, PartialEq)]
pub struct ScrollTraceSummary {
    /// The time between the display's refreshes, in milliseconds, as the platform reported it.
    pub refresh_interval_ms: f64,
    /// Inputs that should move the scroll view: scroll events that scroll and drags of the knob.
    pub inputs: usize,
    /// Commits that showed something new: the scroll view at a new place, or a frame the app drew.
    pub frames: usize,
    /// Of those that followed input, the commits that reached the screen at a later refresh than the first one after
    /// the earliest input they showed.
    pub late_frames: usize,
    /// The commits that followed input, which `late_frames` is a share of.
    pub frames_after_input: usize,
    /// How many refreshes the late frames were late by, together.
    pub refreshes_missed: usize,
    /// Where the scroll view was after each input, as the last move seen before the next input or the end of the
    /// trace.
    pub scroller_offsets_after_inputs: Vec<f64>,
    /// How far the scroll view went before its start, in points, at most.
    pub past_start: f64,
    /// How far the scroll view went beyond its end, in points, at most.
    pub past_end: f64,
    /// How many times the length that scrolls changed after it was first seen.
    pub extent_changes: usize,
    /// While the knob was dragged, how far the knob was from the pointer along the track, at most, as a share of
    /// the track.
    pub knob_lag: Option<f64>,
    /// The slowest frame the app drew, in milliseconds, when the trace holds frames drawn.
    pub slowest_frame_ms: Option<f64>,
    /// The frames whose contents the app reported, kept or new.
    pub frames_reported: usize,
    /// Of those, the frames that drew no blocks.
    pub frames_without_blocks: usize,
    /// Of those, the frames that were the last frame kept while the blocks of a far place were read, which show no
    /// input.
    pub kept_frames: usize,
    /// How far, at most, a new frame drew the notes from where the scroll view's place past an end put them, in
    /// points, when the app reported its frames.
    pub bounce_drawn_apart: Option<f64>,
}

/// Where the app's scroll trace and the native view's trace of the same scroll differ.
#[derive(Clone, Debug, PartialEq)]
pub struct ScrollComparison {
    /// What the app's trace shows.
    pub app: ScrollTraceSummary,
    /// What the native view's trace shows.
    pub native: ScrollTraceSummary,
    /// Each difference, in words.
    pub differences: Vec<String>,
    /// Whether the app's frames late after input are within the Mac budget: at most
    /// [`LATE_FRAMES_BEYOND_THE_NATIVE_VIEW`] more than the native view's.
    pub within_mac_budget: bool,
}

/// Sums up one scroll trace.
#[must_use]
pub fn summarize(trace: &ScrollTrace) -> ScrollTraceSummary {
    let mut entries = trace.entries.clone();
    entries.sort_by(|a, b| a.at_ms().total_cmp(&b.at_ms()));
    let refreshes = RefreshGrid::of(&entries);
    let frames = FrameTiming::of(&entries, &refreshes);
    let (past_start, past_end, extent_changes) = bounces_and_extents(&entries);
    let reported = ReportedFrames::of(&entries);
    ScrollTraceSummary {
        refresh_interval_ms: refreshes.interval_ms,
        inputs: entries.iter().filter(|entry| entry.is_input()).count(),
        frames: frames.frames,
        late_frames: frames.late_frames,
        frames_after_input: frames.frames_after_input,
        refreshes_missed: frames.refreshes_missed,
        scroller_offsets_after_inputs: scroller_offsets_after_inputs(&entries),
        past_start,
        past_end,
        extent_changes,
        knob_lag: knob_lag(&entries),
        slowest_frame_ms: entries
            .iter()
            .filter_map(|entry| match *entry {
                ScrollTraceEntry::FrameDrawn { took_ms, .. } => Some(took_ms),
                _ => None,
            })
            .max_by(f64::total_cmp),
        frames_reported: reported.frames_reported,
        frames_without_blocks: reported.frames_without_blocks,
        kept_frames: reported.kept_frames,
        bounce_drawn_apart: reported.bounce_drawn_apart,
    }
}

/// Compares the app's trace of a scroll with the native view's trace of the same scroll.
#[must_use]
pub fn compare(app: &ScrollTrace, native: &ScrollTrace) -> ScrollComparison {
    let app = summarize(app);
    let native = summarize(native);
    let mut differences = Vec::new();
    differ_in_offsets(&app, &native, &mut differences);
    differ_in_bounce("start", app.past_start, native.past_start, &mut differences);
    differ_in_bounce("end", app.past_end, native.past_end, &mut differences);
    differ_in_late_frames(&app, &native, &mut differences);
    differ_in_knob(&app, &native, &mut differences);
    if app.extent_changes != native.extent_changes {
        differences.push(format!(
            "the length that scrolls changed {} times in the app and {} times in the native view",
            app.extent_changes, native.extent_changes
        ));
    }
    differ_in_reported_frames(&app, &mut differences);
    let within_mac_budget =
        app.late_frames <= native.late_frames + LATE_FRAMES_BEYOND_THE_NATIVE_VIEW;
    ScrollComparison {
        app,
        native,
        differences,
        within_mac_budget,
    }
}

fn differ_in_offsets(
    app: &ScrollTraceSummary,
    native: &ScrollTraceSummary,
    differences: &mut Vec<String>,
) {
    if app.scroller_offsets_after_inputs.len() != native.scroller_offsets_after_inputs.len() {
        differences.push(format!(
            "the app saw {} inputs and the native view {}",
            app.inputs, native.inputs
        ));
        return;
    }
    let moves = |offsets: &[f64]| -> Vec<f64> {
        let start = offsets.first().copied().unwrap_or_default();
        offsets.iter().map(|offset| offset - start).collect()
    };
    let app_travel = moves(&app.scroller_offsets_after_inputs);
    let native_travel = moves(&native.scroller_offsets_after_inputs);
    let differing: Vec<(usize, f64, f64)> = app_travel
        .iter()
        .zip(&native_travel)
        .enumerate()
        .filter(|(_, (app, native))| (*app - *native).abs() > SAME_OFFSET_WITHIN)
        .map(|(index, (app, native))| (index, *app, *native))
        .collect();
    let Some(&(first, app_moved, native_moved)) = differing.first() else {
        return;
    };
    let largest = differing
        .iter()
        .map(|(_, app, native)| (app - native).abs())
        .fold(0.0, f64::max);
    differences.push(format!(
        "the scroll view's offset differs after {} of {} inputs, by up to {largest:.1} points; first after input {}, \
         where the app had moved {app_moved:.1} points since the first input and the native view {native_moved:.1}",
        differing.len(),
        app_travel.len(),
        first + 1
    ));
}

fn differ_in_reported_frames(app: &ScrollTraceSummary, differences: &mut Vec<String>) {
    if app.frames_without_blocks > 0 {
        differences.push(format!(
            "{} of {} frames the app drew showed no blocks",
            app.frames_without_blocks, app.frames_reported
        ));
    }
    if let Some(apart) = app.bounce_drawn_apart
        && apart > SAME_BOUNCE_DRAWN_WITHIN
    {
        differences.push(format!(
            "the app drew the notes up to {apart:.1} points from where the scroll view's bounce put them"
        ));
    }
}

fn differ_in_bounce(end: &str, app: f64, native: f64, differences: &mut Vec<String>) {
    let bounced = |past: f64| past >= A_BOUNCE_AT_LEAST;
    match (bounced(app), bounced(native)) {
        (false, true) => differences.push(format!(
            "no bounce at the {end} in the app: the native view went {native:.1} points past it"
        )),
        (true, false) => differences.push(format!(
            "the app went {app:.1} points past the {end} and the native view did not bounce"
        )),
        (true, true) if (app - native).abs() > SAME_BOUNCE_WITHIN => differences.push(format!(
            "the bounce at the {end} went {app:.1} points past it in the app and {native:.1} in the native view"
        )),
        _ => {}
    }
}

fn differ_in_late_frames(
    app: &ScrollTraceSummary,
    native: &ScrollTraceSummary,
    differences: &mut Vec<String>,
) {
    if app.late_frames > native.late_frames {
        differences.push(format!(
            "{} of {} frames after input were late for the display's refresh (every {:.1} ms) in the app, missing \
             {} refreshes, and {} of {} in the native view",
            app.late_frames,
            app.frames_after_input,
            app.refresh_interval_ms,
            app.refreshes_missed,
            native.late_frames,
            native.frames_after_input
        ));
    }
}

fn differ_in_knob(
    app: &ScrollTraceSummary,
    native: &ScrollTraceSummary,
    differences: &mut Vec<String>,
) {
    if let (Some(app_lag), Some(native_lag)) = (app.knob_lag, native.knob_lag)
        && app_lag - native_lag > SAME_KNOB_LAG_WITHIN
    {
        differences.push(format!(
            "while the knob was dragged it was up to {:.1} % of the track from the pointer in the app and {:.1} % in \
             the native view",
            app_lag * 100.0,
            native_lag * 100.0
        ));
    }
}

struct RefreshGrid {
    interval_ms: f64,
    times_ms: Vec<f64>,
}

impl RefreshGrid {
    fn of(entries: &[ScrollTraceEntry]) -> Self {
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
            if let Some(&last) = times_ms.last()
                && interval_ms > 0.0
            {
                let mut filled = last + interval_ms;
                loop {
                    let missing: f64 = at_ms - filled;
                    if missing.total_cmp(&(interval_ms / GAP_IN_REFRESHES)).is_le() {
                        break;
                    }
                    times_ms.push(filled);
                    filled += interval_ms;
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
struct FrameTiming {
    frames: usize,
    frames_after_input: usize,
    late_frames: usize,
    refreshes_missed: usize,
}

impl FrameTiming {
    fn of(entries: &[ScrollTraceEntry], refreshes: &RefreshGrid) -> Self {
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
struct ReportedFrames {
    frames_reported: usize,
    frames_without_blocks: usize,
    kept_frames: usize,
    bounce_drawn_apart: Option<f64>,
}

impl ReportedFrames {
    fn of(entries: &[ScrollTraceEntry]) -> Self {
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
                    blocks,
                    bounce,
                    kept,
                    ..
                } => {
                    summary.frames_reported += 1;
                    summary.frames_without_blocks += usize::from(blocks == 0);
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

fn scroller_offsets_after_inputs(entries: &[ScrollTraceEntry]) -> Vec<f64> {
    let mut offsets = Vec::new();
    let mut scroller_offset = 0.0;
    let mut input_waiting = false;
    for entry in entries {
        if entry.is_input() {
            if input_waiting {
                offsets.push(scroller_offset);
            }
            input_waiting = true;
        }
        if let ScrollTraceEntry::ScrollerMoved {
            scroller_offset: moved_to,
            ..
        } = *entry
        {
            scroller_offset = moved_to;
        }
    }
    if input_waiting {
        offsets.push(scroller_offset);
    }
    offsets
}

fn bounces_and_extents(entries: &[ScrollTraceEntry]) -> (f64, f64, usize) {
    let mut past_start: f64 = 0.0;
    let mut past_end: f64 = 0.0;
    let mut extent_changes = 0;
    let mut extent: Option<(f64, f64)> = None;
    for entry in entries {
        match *entry {
            ScrollTraceEntry::ScrollerExtent {
                extent: length,
                visible_height,
                ..
            } => {
                if extent.replace((length, visible_height)).is_some() {
                    extent_changes += 1;
                }
            }
            ScrollTraceEntry::ScrollerMoved {
                scroller_offset, ..
            } => {
                past_start = past_start.max(-scroller_offset);
                if let Some((length, visible_height)) = extent {
                    let end = (length - visible_height).max(0.0);
                    past_end = past_end.max(scroller_offset - end);
                }
            }
            _ => {}
        }
    }
    (past_start, past_end, extent_changes)
}

fn knob_lag(entries: &[ScrollTraceEntry]) -> Option<f64> {
    let mut pointer = None;
    let mut lag: Option<f64> = None;
    for entry in entries {
        match *entry {
            ScrollTraceEntry::KnobDragged { track_fraction, .. } => pointer = Some(track_fraction),
            ScrollTraceEntry::Committed { knob_fraction, .. } => {
                if let Some(pointer) = pointer {
                    let distance = (knob_fraction - pointer).abs();
                    lag = Some(lag.map_or(distance, |lag| lag.max(distance)));
                }
            }
            _ => {}
        }
    }
    lag
}

impl fmt::Display for ScrollTraceSummary {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let late_share = if self.frames_after_input == 0 {
            0.0
        } else {
            100.0 * f64::from(u32::try_from(self.late_frames).unwrap_or(u32::MAX))
                / f64::from(u32::try_from(self.frames_after_input).unwrap_or(u32::MAX))
        };
        write!(
            f,
            "{} inputs, {} frames, {} of {} frames after input late for a refresh every {:.2} ms ({late_share:.1} %), \
             {} refreshes missed; past the start {:.1} points, past the end {:.1} points; the length that scrolls \
             changed {} times",
            self.inputs,
            self.frames,
            self.late_frames,
            self.frames_after_input,
            self.refresh_interval_ms,
            self.refreshes_missed,
            self.past_start,
            self.past_end,
            self.extent_changes
        )?;
        if let Some(lag) = self.knob_lag {
            write!(
                f,
                "; the knob up to {:.1} % of the track from the pointer",
                lag * 100.0
            )?;
        }
        if let Some(slowest) = self.slowest_frame_ms {
            write!(f, "; the slowest frame drawn took {slowest:.1} ms")?;
        }
        if self.frames_reported > 0 {
            write!(
                f,
                "; of {} frames drawn, {} showed no blocks and {} were kept while a far place was read",
                self.frames_reported, self.frames_without_blocks, self.kept_frames
            )?;
        }
        if let Some(apart) = self.bounce_drawn_apart {
            write!(
                f,
                "; the notes drawn at most {apart:.1} points from the scroll view's bounce"
            )?;
        }
        Ok(())
    }
}

impl fmt::Display for ScrollComparison {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "app: {}", self.app)?;
        writeln!(f, "native view: {}", self.native)?;
        let budget = if self.within_mac_budget {
            "within"
        } else {
            "over"
        };
        writeln!(
            f,
            "frames late after input: {} in the app and {} in the native view, {budget} the Mac budget of {} more",
            self.app.late_frames, self.native.late_frames, LATE_FRAMES_BEYOND_THE_NATIVE_VIEW
        )?;
        if self.differences.is_empty() {
            return writeln!(f, "no differences");
        }
        for difference in &self.differences {
            writeln!(f, "- {difference}")?;
        }
        Ok(())
    }
}
