use std::cell::RefCell;
use std::fmt::Write;
use std::time::{Duration, Instant};

use drawing_vello::measuring::take_drawn_parts;

const NO_CAUSE: &str = "other";
/// A gap between two frames at least this long is a pause between two motions, not a slow frame.
const PAUSE_MS: f64 = 250.0;
const FRAME_COLUMNS: [&str; 13] = [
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

/// What was recorded between [`begin_section`] and [`end_section`].
#[derive(Clone, Debug, PartialEq)]
pub struct Section {
    /// What was measured, in words.
    pub label: String,
    /// When it began and ended, since the first section began.
    pub span_ms: (f64, f64),
    /// Each frame presented.
    pub frames: Vec<FrameParts>,
    /// Each refresh the pass's display link called: its time and how long the refresh lasts.
    pub ticks: Vec<(f64, f64)>,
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
            section.ticks.push(tick);
        }
    });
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
    let tick_refreshes: Vec<f64> = section.ticks.iter().map(|tick| tick.1).collect();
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
    let columns: [(&'static str, Vec<f64>); 10] = [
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
        parts: columns
            .into_iter()
            .filter_map(|(name, values)| spread(&values).map(|spread| (name, spread)))
            .collect(),
        causes,
    }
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
         \"pause_ms\":{},\"frames_by_cause\":{{{}}},\"parts\":{{{}}}}}",
        summary.frames,
        json_number(summary.seconds),
        json_number(summary.refresh_ms),
        summary.refresh_is_measured,
        json_number(summary.frames_per_refresh()),
        summary.two_refreshes_or_more,
        summary.pauses,
        json_number(PAUSE_MS),
        causes.join(","),
        parts.join(",")
    )
}

fn json_of_section(section: &Section, shortest_refresh_ms: f64) -> String {
    let frames: Vec<String> = section.frames.iter().map(json_of_frame).collect();
    let ticks: Vec<String> = section
        .ticks
        .iter()
        .map(|(at, refresh)| format!("[{},{}]", json_number(*at), json_number(*refresh)))
        .collect();
    let touches: Vec<String> = section
        .touches_ms
        .iter()
        .copied()
        .map(json_number)
        .collect();
    format!(
        "{{\"label\":{},\"began_ms\":{},\"ended_ms\":{},\"summary\":{},\"frame_columns\":[{}],\
         \"frames\":[{}],\"ticks_at_ms_and_refresh_ms\":[{}],\"touches_at_ms\":[{}]}}",
        json_string(&section.label),
        json_number(section.span_ms.0),
        json_number(section.span_ms.1),
        json_of_summary(&summary_of(section, shortest_refresh_ms)),
        FRAME_COLUMNS.map(json_string).join(","),
        frames.join(","),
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
        let _ = writeln!(
            text,
            "{}: {} frames, {} took 2 refreshes or more of {:.1} ms; drawing {:.1} ms ({:.1}, {:.1})",
            section.label,
            summary.frames,
            summary.two_refreshes_or_more,
            summary.refresh_ms,
            drawing[0],
            drawing[1],
            drawing[2]
        );
    }
    text
}
