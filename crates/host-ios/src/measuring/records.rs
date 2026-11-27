use std::cell::RefCell;
use std::collections::HashMap;
use std::fmt::Write;
use std::time::{Duration, Instant};

use drawing_vello::measuring::{
    Marker, take_drawn_parts, take_finished_markers, take_presented_markers,
};

const NO_CAUSE: &str = "other";
/// A gap between two frames at least this long is a pause between two motions, not a slow frame.
const PAUSE_MS: f64 = 250.0;
const TICK_COLUMNS: [&str; 4] = ["at_ms", "refresh_ms", "frame_wanted", "frame_presented"];
const FRAME_COLUMNS: [&str; 15] = [
    "at_ms",
    "cause",
    "events_ms",
    "display_list_ms",
    "next_texture_ms",
    "scene_ms",
    "render_ms",
    "submit_and_present_ms",
    "layout_pass_ms",
    "layers",
    "waited_for_graphics_card_ms",
    "tick_ms",
    "refresh_ms",
    "graphics_card_finished_after_submit_ms",
    "presented_ms",
];

/// One frame presented while a section recorded, with each part in milliseconds.
#[derive(Clone, Debug, PartialEq)]
pub struct FrameParts {
    /// When it was presented, since the first section began.
    pub at_ms: f64,
    /// What asked for it: a touch, a scroll, a wake, or a test draw.
    pub cause: &'static str,
    /// The app's part outside the layout pass since the frame before: the events the host passed it.
    pub events_ms: f64,
    /// Building the display list.
    pub display_list_ms: f64,
    /// Waiting for each layer's next texture.
    pub next_texture_ms: f64,
    /// Building the renderer's scenes.
    pub scene_ms: f64,
    /// The renderer's `render`.
    pub render_ms: f64,
    /// Submitting and presenting.
    pub submit_and_present_ms: f64,
    /// The whole layout pass the frame was drawn in.
    pub layout_pass_ms: Option<f64>,
    /// How many layers were drawn: the frame's, and the one over the selection.
    pub layers: usize,
    /// The wait for the graphics card, when the pass asked for it.
    pub waited_for_graphics_card_ms: Option<f64>,
    /// The display link's time for the refresh that fed the frame, and how long that refresh lasts.
    pub tick: Option<(f64, f64)>,
    /// From the frame's commands being submitted until the graphics card had finished them, as the marker
    /// committed after them says, once [`fill_graphics_card_times`] has found it finished. The frame's main thread
    /// waited for none of it.
    pub graphics_card_ms: Option<f64>,
    /// The markers committed after the frame's commands that are not yet known to have finished.
    pub markers: Vec<Marker>,
    /// The marker of the frame's last layer, whose drawable says when it reached the screen.
    pub presented_marker: Option<Marker>,
    /// When the frame reached the screen, on the clock of `tick`, where the drawable said; 0 when it never did.
    pub presented_ms: Option<f64>,
}

impl FrameParts {
    fn drawing_ms(&self) -> f64 {
        self.display_list_ms
            + self.next_texture_ms
            + self.scene_ms
            + self.render_ms
            + self.submit_and_present_ms
    }
}

/// One refresh the pass's display link called, with what the host did until the next one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tick {
    /// The display link's time for the refresh, in milliseconds.
    pub at_ms: f64,
    /// How long the refresh lasts: until the display link's target time.
    pub refresh_ms: f64,
    /// Whether a layout pass wanted a frame that differs from the one on screen.
    pub frame_wanted: bool,
    /// Whether a frame was presented.
    pub frame_presented: bool,
}

/// What was recorded between [`begin_section`] and [`end_section`].
#[derive(Clone, Debug, PartialEq)]
pub struct Section {
    /// What was measured, in words.
    pub label: String,
    /// When it began and ended, since the first section began.
    pub span_ms: (f64, f64),
    /// Each frame presented.
    pub frames: Vec<FrameParts>,
    /// Each refresh the pass's display link called.
    pub ticks: Vec<Tick>,
    /// The platform's time of each touch event that reached the host, in milliseconds.
    pub touches_ms: Vec<f64>,
}

struct Recorder {
    epoch: Instant,
    section: Option<Section>,
    cause: &'static str,
    events: Duration,
    tick: Option<(f64, f64)>,
    frame_in_layout_pass: bool,
}

thread_local! {
    static RECORDER: RefCell<Option<Recorder>> = const { RefCell::new(None) };
}

fn with_recorder<R>(call: impl FnOnce(&mut Recorder) -> R) -> R {
    RECORDER.with_borrow_mut(|slot| {
        call(slot.get_or_insert_with(|| Recorder {
            epoch: Instant::now(),
            section: None,
            cause: NO_CAUSE,
            events: Duration::ZERO,
            tick: None,
            frame_in_layout_pass: false,
        }))
    })
}

fn milliseconds(duration: Duration) -> f64 {
    duration.as_secs_f64() * 1000.0
}

/// Starts recording a section named `label`, ending one that still records.
pub fn begin_section(label: &str) {
    let _ = take_drawn_parts();
    with_recorder(|recorder| {
        let now = milliseconds(recorder.epoch.elapsed());
        recorder.events = Duration::ZERO;
        recorder.tick = None;
        recorder.cause = NO_CAUSE;
        recorder.section = Some(Section {
            label: label.to_owned(),
            span_ms: (now, now),
            frames: Vec::new(),
            ticks: Vec::new(),
            touches_ms: Vec::new(),
        });
    });
}

/// Ends the section that records and gives it, or `None` when none does.
pub fn end_section() -> Option<Section> {
    with_recorder(|recorder| {
        let mut section = recorder.section.take()?;
        section.span_ms.1 = milliseconds(recorder.epoch.elapsed());
        Some(section)
    })
}

/// How many frames the section that records holds so far.
#[must_use]
pub fn frames_in_section() -> usize {
    with_recorder(|recorder| {
        recorder
            .section
            .as_ref()
            .map_or(0, |section| section.frames.len())
    })
}

/// Names what asks for the next frame.
pub fn note_cause(cause: &'static str) {
    with_recorder(|recorder| recorder.cause = cause);
}

/// Adds `spent` to the app's part of the next frame.
pub fn note_event_time(spent: Duration) {
    with_recorder(|recorder| recorder.events += spent);
}

/// Notes a refresh of the pass's display link: its time and the time of the refresh after it, in seconds.
pub fn note_tick(timestamp: f64, target_timestamp: f64) {
    with_recorder(|recorder| {
        let tick = (timestamp * 1000.0, (target_timestamp - timestamp) * 1000.0);
        recorder.tick = Some(tick);
        if let Some(section) = recorder.section.as_mut() {
            section.ticks.push(Tick {
                at_ms: tick.0,
                refresh_ms: tick.1,
                frame_wanted: false,
                frame_presented: false,
            });
        }
    });
}

fn with_last_tick(call: impl FnOnce(&mut Tick)) {
    with_recorder(|recorder| {
        if let Some(tick) = recorder
            .section
            .as_mut()
            .and_then(|section| section.ticks.last_mut())
        {
            call(tick);
        }
    });
}

/// Notes that a layout pass wants a frame, for the refresh the display link last called.
pub fn note_frame_wanted() {
    with_last_tick(|tick| tick.frame_wanted = true);
}

/// Notes that the frame a layout pass wanted is the one on screen already, so none was owed for it.
pub fn note_frame_unchanged() {
    with_last_tick(|tick| tick.frame_wanted = tick.frame_presented);
}

/// Notes a touch event the platform timed at `timestamp` seconds.
pub fn note_touch(timestamp: f64) {
    with_recorder(|recorder| {
        if let Some(section) = recorder.section.as_mut() {
            section.touches_ms.push(timestamp * 1000.0);
        }
    });
}

/// Notes a frame drawn now, whose display list took `display_list` to build, taking its parts from the renderer.
/// It is recorded when it was presented and a section records.
pub fn note_frame(display_list: Duration, presented: bool) {
    let parts = take_drawn_parts();
    with_recorder(|recorder| {
        let cause = std::mem::replace(&mut recorder.cause, NO_CAUSE);
        let events = std::mem::take(&mut recorder.events);
        let tick = recorder.tick.take();
        let at_ms = milliseconds(recorder.epoch.elapsed());
        let Some(section) = recorder.section.as_mut().filter(|_| presented) else {
            return;
        };
        if let Some(tick) = section.ticks.last_mut() {
            tick.frame_wanted = true;
            tick.frame_presented = true;
        }
        let sum = |part: fn(&drawing_vello::measuring::DrawnParts) -> Duration| {
            milliseconds(parts.iter().map(part).sum())
        };
        let waited: Vec<Duration> = parts
            .iter()
            .filter_map(|parts| parts.waited_for_graphics_card)
            .collect();
        section.frames.push(FrameParts {
            at_ms,
            cause,
            events_ms: milliseconds(events),
            display_list_ms: milliseconds(display_list),
            next_texture_ms: sum(|parts| parts.next_texture),
            scene_ms: sum(|parts| parts.scene),
            render_ms: sum(|parts| parts.render),
            submit_and_present_ms: sum(|parts| parts.submit_and_present),
            layout_pass_ms: None,
            layers: parts.len(),
            waited_for_graphics_card_ms: (!waited.is_empty())
                .then(|| milliseconds(waited.iter().sum())),
            tick,
            graphics_card_ms: None,
            markers: parts.iter().filter_map(|parts| parts.marker).collect(),
            presented_marker: parts.iter().filter_map(|parts| parts.marker).last(),
            presented_ms: None,
        });
        recorder.frame_in_layout_pass = true;
    });
}

/// Notes that a layout pass ended which took `spent`, for the frame drawn in it, if one was.
pub fn note_layout_pass(spent: Duration) {
    with_recorder(|recorder| {
        if std::mem::take(&mut recorder.frame_in_layout_pass)
            && let Some(frame) = recorder
                .section
                .as_mut()
                .and_then(|section| section.frames.last_mut())
        {
            frame.layout_pass_ms = Some(milliseconds(spent));
        }
    });
}

thread_local! {
    static FINISHED: RefCell<HashMap<Marker, Duration>> = RefCell::new(HashMap::new());
    static PRESENTED: RefCell<HashMap<Marker, f64>> = RefCell::new(HashMap::new());
}

fn fill_presented_times(sections: &mut [Section]) {
    PRESENTED.with_borrow_mut(|presented| {
        presented.extend(take_presented_markers());
        for frame in sections.iter_mut().flat_map(|section| &mut section.frames) {
            if let Some(at) = frame.presented_marker.and_then(|marker| presented.remove(&marker)) {
                frame.presented_ms = Some(at);
                frame.presented_marker = None;
            }
        }
    });
}

/// Gives each frame of `sections` whose markers have all finished the time the graphics card took to finish its
/// commands: the longest of its markers' times, since a frame's layers are drawn one after another.
pub fn fill_graphics_card_times(sections: &mut [Section]) {
    fill_presented_times(sections);
    FINISHED.with_borrow_mut(|finished| {
        finished.extend(take_finished_markers());
        for frame in sections.iter_mut().flat_map(|section| &mut section.frames) {
            if frame.markers.is_empty() {
                continue;
            }
            let times: Option<Vec<Duration>> = frame
                .markers
                .iter()
                .map(|marker| finished.get(marker).copied())
                .collect();
            if let Some(times) = times {
                frame.graphics_card_ms = times.into_iter().max().map(milliseconds);
                for marker in frame.markers.drain(..) {
                    finished.remove(&marker);
                }
            }
        }
    });
}

/// The median, the value 95 in 100 are within, and the largest of `values`, or `None` when there are none.
fn spread(values: &[f64]) -> Option<[f64; 3]> {
    let mut sorted: Vec<f64> = values
        .iter()
        .copied()
        .filter(|value| value.is_finite())
        .collect();
    if sorted.is_empty() {
        return None;
    }
    sorted.sort_by(f64::total_cmp);
    let at = |hundredths: usize| sorted[((sorted.len() - 1) * hundredths).div_ceil(100)];
    Some([at(50), at(95), sorted[sorted.len() - 1]])
}

struct Summary {
    frames: usize,
    seconds: f64,
    refresh_ms: f64,
    refresh_is_measured: bool,
    moving_ms: f64,
    two_refreshes_or_more: usize,
    pauses: usize,
    ticks: usize,
    ticks_with_a_frame_wanted_and_none_presented: usize,
    ticks_with_no_frame_wanted: usize,
    refreshes_the_display_link_skipped: usize,
    parts: Vec<(&'static str, [f64; 3])>,
    causes: Vec<(&'static str, usize)>,
}

impl Summary {
    fn frames_per_refresh(&self) -> f64 {
        if self.moving_ms > 0.0 {
            self.frames as f64 / (self.moving_ms / self.refresh_ms)
        } else {
            0.0
        }
    }
}

fn summary_of(section: &Section, shortest_refresh_ms: f64) -> Summary {
    let tick_refreshes: Vec<f64> = section.ticks.iter().map(|tick| tick.refresh_ms).collect();
    let measured = spread(&tick_refreshes).map(|[median, _, _]| median);
    let refresh_ms = measured
        .filter(|refresh| *refresh > 0.0)
        .unwrap_or(shortest_refresh_ms);
    let intervals: Vec<f64> = section
        .frames
        .windows(2)
        .map(|pair| pair[1].at_ms - pair[0].at_ms)
        .collect();
    let moving: Vec<f64> = intervals
        .iter()
        .copied()
        .filter(|interval| *interval < PAUSE_MS)
        .collect();
    let column = |value: fn(&FrameParts) -> Option<f64>| -> Vec<f64> {
        section.frames.iter().filter_map(value).collect()
    };
    let columns: [(&'static str, Vec<f64>); 12] = [
        ("events_ms", column(|frame| Some(frame.events_ms))),
        (
            "display_list_ms",
            column(|frame| Some(frame.display_list_ms)),
        ),
        (
            "next_texture_ms",
            column(|frame| Some(frame.next_texture_ms)),
        ),
        ("scene_ms", column(|frame| Some(frame.scene_ms))),
        ("render_ms", column(|frame| Some(frame.render_ms))),
        (
            "submit_and_present_ms",
            column(|frame| Some(frame.submit_and_present_ms)),
        ),
        ("drawing_ms", column(|frame| Some(frame.drawing_ms()))),
        ("layout_pass_ms", column(|frame| frame.layout_pass_ms)),
        (
            "waited_for_graphics_card_ms",
            column(|frame| frame.waited_for_graphics_card_ms),
        ),
        (
            "graphics_card_finished_after_submit_ms",
            column(|frame| frame.graphics_card_ms),
        ),
        (
            "on_screen_after_tick_ms",
            column(|frame| {
                let presented = frame.presented_ms.filter(|presented| *presented > 0.0)?;
                Some(presented - frame.tick?.0)
            }),
        ),
        ("since_last_frame_ms", moving.clone()),
    ];
    let mut causes: Vec<(&'static str, usize)> = Vec::new();
    for frame in &section.frames {
        match causes.iter_mut().find(|(cause, _)| *cause == frame.cause) {
            Some((_, count)) => *count += 1,
            None => causes.push((frame.cause, 1)),
        }
    }
    Summary {
        frames: section.frames.len(),
        seconds: (section.span_ms.1 - section.span_ms.0) / 1000.0,
        refresh_ms,
        refresh_is_measured: measured.is_some(),
        moving_ms: moving.iter().sum(),
        two_refreshes_or_more: moving
            .iter()
            .filter(|interval| **interval > refresh_ms * 1.5)
            .count(),
        pauses: intervals.len() - moving.len(),
        ticks: section.ticks.len(),
        ticks_with_a_frame_wanted_and_none_presented: section
            .ticks
            .iter()
            .filter(|tick| tick.frame_wanted && !tick.frame_presented)
            .count(),
        ticks_with_no_frame_wanted: section
            .ticks
            .iter()
            .filter(|tick| !tick.frame_wanted)
            .count(),
        refreshes_the_display_link_skipped: skipped_refreshes(&section.ticks, refresh_ms),
        parts: columns
            .into_iter()
            .filter_map(|(name, values)| spread(&values).map(|spread| (name, spread)))
            .collect(),
        causes,
    }
}

/// How many refreshes passed between two calls of the display link with no call of their own, which is the main
/// thread too busy to take one or the system holding the link back.
fn skipped_refreshes(ticks: &[Tick], refresh_ms: f64) -> usize {
    if refresh_ms <= 0.0 {
        return 0;
    }
    ticks
        .windows(2)
        .map(|pair| {
            let refreshes = ((pair[1].at_ms - pair[0].at_ms) / refresh_ms).round();
            if refreshes.is_finite() && refreshes > 1.0 {
                #[expect(
                    clippy::cast_possible_truncation,
                    clippy::cast_sign_loss,
                    reason = "a count of refreshes above 1, far below what a usize holds"
                )]
                let skipped = refreshes as usize - 1;
                skipped
            } else {
                0
            }
        })
        .sum()
}

/// `text` as a JSON string, with its quotes.
#[must_use]
pub fn json_string(text: &str) -> String {
    let mut json = String::with_capacity(text.len() + 2);
    json.push('"');
    for character in text.chars() {
        match character {
            '"' => json.push_str("\\\""),
            '\\' => json.push_str("\\\\"),
            '\n' => json.push_str("\\n"),
            control if u32::from(control) < 0x20 => {
                let _ = write!(json, "\\u{:04x}", u32::from(control));
            }
            other => json.push(other),
        }
    }
    json.push('"');
    json
}

fn json_number(value: f64) -> String {
    if value.is_finite() {
        format!("{value:.3}")
    } else {
        "null".to_owned()
    }
}

fn json_optional(value: Option<f64>) -> String {
    value.map_or_else(|| "null".to_owned(), json_number)
}

fn json_of_frame(frame: &FrameParts) -> String {
    let cells = [
        json_number(frame.at_ms),
        json_string(frame.cause),
        json_number(frame.events_ms),
        json_number(frame.display_list_ms),
        json_number(frame.next_texture_ms),
        json_number(frame.scene_ms),
        json_number(frame.render_ms),
        json_number(frame.submit_and_present_ms),
        json_optional(frame.layout_pass_ms),
        frame.layers.to_string(),
        json_optional(frame.waited_for_graphics_card_ms),
        json_optional(frame.tick.map(|tick| tick.0)),
        json_optional(frame.tick.map(|tick| tick.1)),
        json_optional(frame.graphics_card_ms),
        json_optional(frame.presented_ms),
    ];
    format!("[{}]", cells.join(","))
}

fn json_of_summary(summary: &Summary) -> String {
    let parts: Vec<String> = summary
        .parts
        .iter()
        .map(|(name, [median, within_95, largest])| {
            format!(
                "{}:{{\"median\":{},\"95_in_100\":{},\"slowest\":{}}}",
                json_string(name),
                json_number(*median),
                json_number(*within_95),
                json_number(*largest)
            )
        })
        .collect();
    let causes: Vec<String> = summary
        .causes
        .iter()
        .map(|(cause, count)| format!("{}:{count}", json_string(cause)))
        .collect();
    format!(
        "{{\"frames\":{},\"seconds\":{},\"refresh_ms\":{},\"refresh_is_measured\":{},\
         \"frames_per_refresh\":{},\"frames_that_took_two_refreshes_or_more\":{},\"pauses\":{},\
         \"pause_ms\":{},\"ticks\":{},\"ticks_with_a_frame_wanted_and_none_presented\":{},\
         \"ticks_with_no_frame_wanted\":{},\"refreshes_the_display_link_skipped\":{},\
         \"frames_by_cause\":{{{}}},\"parts\":{{{}}}}}",
        summary.frames,
        json_number(summary.seconds),
        json_number(summary.refresh_ms),
        summary.refresh_is_measured,
        json_number(summary.frames_per_refresh()),
        summary.two_refreshes_or_more,
        summary.pauses,
        json_number(PAUSE_MS),
        summary.ticks,
        summary.ticks_with_a_frame_wanted_and_none_presented,
        summary.ticks_with_no_frame_wanted,
        summary.refreshes_the_display_link_skipped,
        causes.join(","),
        parts.join(",")
    )
}

fn json_of_section(section: &Section, shortest_refresh_ms: f64) -> String {
    let frames: Vec<String> = section.frames.iter().map(json_of_frame).collect();
    let ticks: Vec<String> = section
        .ticks
        .iter()
        .map(|tick| {
            format!(
                "[{},{},{},{}]",
                json_number(tick.at_ms),
                json_number(tick.refresh_ms),
                u8::from(tick.frame_wanted),
                u8::from(tick.frame_presented)
            )
        })
        .collect();
    let touches: Vec<String> = section
        .touches_ms
        .iter()
        .copied()
        .map(json_number)
        .collect();
    format!(
        "{{\"label\":{},\"began_ms\":{},\"ended_ms\":{},\"summary\":{},\"frame_columns\":[{}],\
         \"frames\":[{}],\"tick_columns\":[{}],\"ticks\":[{}],\"touches_at_ms\":[{}]}}",
        json_string(&section.label),
        json_number(section.span_ms.0),
        json_number(section.span_ms.1),
        json_of_summary(&summary_of(section, shortest_refresh_ms)),
        FRAME_COLUMNS.map(json_string).join(","),
        frames.join(","),
        TICK_COLUMNS.map(json_string).join(","),
        ticks.join(","),
        touches.join(",")
    )
}

/// The JSON document of one post: `facts`, each a name with its value already as JSON, such as the device and the
/// pass; `numbers`, such as the footprints; and `sections` with every frame and a summary of each, where
/// `shortest_refresh_ms` stands in for a section whose refreshes no display link measured.
#[must_use]
pub fn json_of_post(
    facts: &[(&str, String)],
    numbers: &[(String, f64)],
    sections: &[Section],
    shortest_refresh_ms: f64,
) -> String {
    let mut fields: Vec<String> = facts
        .iter()
        .map(|(name, value)| format!("{}:{value}", json_string(name)))
        .collect();
    let numbers: Vec<String> = numbers
        .iter()
        .map(|(name, value)| format!("{}:{}", json_string(name), json_number(*value)))
        .collect();
    fields.push(format!("\"numbers\":{{{}}}", numbers.join(",")));
    let sections: Vec<String> = sections
        .iter()
        .map(|section| json_of_section(section, shortest_refresh_ms))
        .collect();
    fields.push(format!("\"sections\":[{}]", sections.join(",\n")));
    format!("{{{}}}\n", fields.join(",\n"))
}

/// A few lines for each section and number, for the measuring screen.
#[must_use]
pub fn text_of_summaries(
    numbers: &[(String, f64)],
    sections: &[Section],
    shortest_refresh_ms: f64,
) -> String {
    let mut text = String::new();
    for (name, value) in numbers {
        let _ = writeln!(text, "{name}: {value:.1}");
    }
    for section in sections {
        let summary = summary_of(section, shortest_refresh_ms);
        let drawing = summary
            .parts
            .iter()
            .find(|(name, _)| *name == "drawing_ms")
            .map_or([0.0; 3], |(_, spread)| *spread);
        let graphics_card = summary
            .parts
            .iter()
            .find(|(name, _)| *name == "graphics_card_finished_after_submit_ms")
            .map_or_else(String::new, |(_, spread)| {
                format!(
                    "; graphics card {:.1} ms ({:.1}, {:.1})",
                    spread[0], spread[1], spread[2]
                )
            });
        let _ = writeln!(
            text,
            "{}: {} frames, {} took 2 refreshes or more of {:.1} ms; drawing {:.1} ms ({:.1}, {:.1}){}; of {} \
             ticks {} wanted a frame and got none, {} refreshes skipped",
            section.label,
            summary.frames,
            summary.two_refreshes_or_more,
            summary.refresh_ms,
            drawing[0],
            drawing[1],
            drawing[2],
            graphics_card,
            summary.ticks,
            summary.ticks_with_a_frame_wanted_and_none_presented,
            summary.refreshes_the_display_link_skipped
        );
    }
    text
}
