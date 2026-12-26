use std::fmt::Write;

use geometry::whole_count_nearest;

use super::records::{FrameParts, Section, SectionKind, Tick};

const PAUSE_MS: f64 = 250.0;
const FRAME_BUDGET_SHARE: f64 = 0.95;
/// The name a post gives the time from the program starting to its first frame presented.
pub const COLD_OPEN_NUMBER: &str =
    "milliseconds from the program starting to its first frame presented";
const TICK_COLUMNS: [&str; 4] = ["at_ms", "refresh_ms", "frame_wanted", "frame_presented"];
const FRAME_COLUMNS: [&str; 9] = [
    "at_ms",
    "cause",
    "events_ms",
    "app_part_ms",
    "drawing_on_main_thread_ms",
    "layout_pass_ms",
    "tick_ms",
    "refresh_ms",
    "drawing_ms",
];

const KEPT_IMAGE_COLUMNS: [&str; 4] = ["drawn_again", "drawn_ahead", "only_composed", "bytes_kept"];

/// What the app's own sections of a pass show against the two frame budgets: each frame's drawing, the main thread
/// and the graphics card together, and the refreshes that wanted a frame and got none.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FrameBudgetMeasurements {
    /// The sections of the app's own frames the pass that drives itself made.
    pub sections: usize,
    /// Their frames the graphics card reported finished.
    pub frames_finished: usize,
    /// Their frames whose finishing it will never report, each counted as slower than any finished.
    pub frames_lost: usize,
    /// Their frames whose finishing it had not reported when the post was built, each counted as slower than any
    /// finished.
    pub frames_unreported: usize,
    /// The drawing time the share asked for is within, by the nearest rank, or 0 with no frame.
    pub drawing_ms_at_share: f64,
    /// The slowest frame's drawing, or 0 with no frame.
    pub slowest_drawing_ms: f64,
    /// The display link's refreshes in which a layout pass wanted a frame, with each refresh the display link
    /// skipped after one, while the main thread was held, as the frame wanted was still owed through it.
    pub refreshes_wanting_a_frame: usize,
    /// Of those, the refreshes that got no frame, each skipped refresh among them.
    pub refreshes_without_a_frame: usize,
}

/// `count` as a number for a post.
#[must_use]
pub fn count_as_number(count: usize) -> f64 {
    u32::try_from(count).map_or_else(|_| f64::from(u32::MAX), f64::from)
}

/// Measures the sections of the app's own frames the pass that drives itself made, [`SectionKind::App`], against
/// the frame budgets, the drawing at the nearest rank of `share` of the frames.
#[must_use]
pub fn frame_budget_measurements(sections: &[Section], share: f64) -> FrameBudgetMeasurements {
    let app_sections: Vec<&Section> = sections
        .iter()
        .filter(|section| section.kind == SectionKind::App)
        .collect();
    let frames: Vec<Option<f64>> = app_sections
        .iter()
        .flat_map(|section| &section.frames)
        .map(|frame| frame.drawing_ms)
        .collect();
    let frames_unreported = frames.iter().filter(|drawn| drawn.is_none()).count();
    let mut drawing: Vec<f64> = frames
        .iter()
        .map(|drawn| drawn.unwrap_or(f64::INFINITY))
        .collect();
    drawing.sort_by(f64::total_cmp);
    let frames_lost =
        drawing.iter().filter(|drawn| drawn.is_infinite()).count() - frames_unreported;
    let (refreshes_wanting_a_frame, refreshes_without_a_frame) = app_sections
        .iter()
        .map(|section| refreshes_wanting_and_without_a_frame(section))
        .fold(
            (0, 0),
            |(wanting, without), (more_wanting, more_without)| {
                (wanting + more_wanting, without + more_without)
            },
        );
    let ranks = drawing.len();
    let rank = (1..=ranks)
        .find(|&rank| count_as_number(rank) >= share * count_as_number(ranks))
        .unwrap_or(ranks);
    FrameBudgetMeasurements {
        sections: app_sections.len(),
        frames_finished: ranks - frames_lost - frames_unreported,
        frames_lost,
        frames_unreported,
        drawing_ms_at_share: rank
            .checked_sub(1)
            .and_then(|index| drawing.get(index))
            .copied()
            .unwrap_or(0.0),
        slowest_drawing_ms: drawing
            .iter()
            .copied()
            .filter(|drawn| drawn.is_finite())
            .fold(0.0, f64::max),
        refreshes_wanting_a_frame,
        refreshes_without_a_frame,
    }
}

fn refreshes_wanting_and_without_a_frame(section: &Section) -> (usize, usize) {
    let tick_refreshes: Vec<f64> = section.ticks.iter().map(|tick| tick.refresh_ms).collect();
    let refresh_ms = spread(&tick_refreshes).map_or(0.0, |[median, _, _]| median);
    let mut wanting = 0;
    let mut without = 0;
    for (index, tick) in section.ticks.iter().enumerate() {
        if !tick.frame_wanted {
            continue;
        }
        let skipped = section
            .ticks
            .get(index + 1)
            .map_or(0, |next| skipped_refreshes(&[*tick, *next], refresh_ms));
        wanting += 1 + skipped;
        without += usize::from(!tick.frame_presented) + skipped;
    }
    (wanting, without)
}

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
    two_refreshes_or_more: usize,
    pauses: usize,
    ticks: usize,
    ticks_with_a_frame_wanted_and_none_presented: usize,
    ticks_with_no_frame_wanted: usize,
    refreshes_the_display_link_skipped: usize,
    parts: Vec<(&'static str, [f64; 3])>,
    drawing: Option<[f64; 3]>,
    frames_lost: usize,
    causes: Vec<(&'static str, usize)>,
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
    let columns: [(&'static str, Vec<f64>); 5] = [
        ("events_ms", column(|frame| Some(frame.events_ms))),
        ("app_part_ms", column(|frame| Some(frame.app_part_ms))),
        (
            "drawing_on_main_thread_ms",
            column(|frame| Some(frame.drawing_on_main_thread_ms)),
        ),
        ("layout_pass_ms", column(|frame| frame.layout_pass_ms)),
        ("since_last_frame_ms", moving.clone()),
    ];
    let drawing = column(|frame| frame.drawing_ms);
    let causes = causes_of(&section.frames);
    Summary {
        frames: section.frames.len(),
        seconds: (section.span_ms.1 - section.span_ms.0) / 1000.0,
        refresh_ms,
        refresh_is_measured: measured.is_some(),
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
        drawing: spread(&drawing),
        frames_lost: drawing.iter().filter(|drawn| drawn.is_infinite()).count(),
        causes,
    }
}

fn causes_of(frames: &[FrameParts]) -> Vec<(&'static str, usize)> {
    let mut causes: Vec<(&'static str, usize)> = Vec::new();
    for frame in frames {
        match causes.iter_mut().find(|(cause, _)| *cause == frame.cause) {
            Some((_, count)) => *count += 1,
            None => causes.push((frame.cause, 1)),
        }
    }
    causes
}

fn skipped_refreshes(ticks: &[Tick], refresh_ms: f64) -> usize {
    if refresh_ms <= 0.0 {
        return 0;
    }
    ticks
        .windows(2)
        .map(|pair| {
            whole_count_nearest((pair[1].at_ms - pair[0].at_ms) / refresh_ms).saturating_sub(1)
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

fn json_of_spread(name: &str, [median, within_95, largest]: [f64; 3]) -> String {
    format!(
        "{}:{{\"median\":{},\"95_in_100\":{},\"slowest\":{}}}",
        json_string(name),
        json_number(median),
        json_number(within_95),
        json_number(largest)
    )
}

fn json_of_frame(frame: &FrameParts) -> String {
    let cells = [
        json_number(frame.at_ms),
        json_string(frame.cause),
        json_number(frame.events_ms),
        json_number(frame.app_part_ms),
        json_number(frame.drawing_on_main_thread_ms),
        json_optional(frame.layout_pass_ms),
        json_optional(frame.tick.map(|tick| tick.0)),
        json_optional(frame.tick.map(|tick| tick.1)),
        json_optional(frame.drawing_ms),
    ];
    format!("[{}]", cells.join(","))
}

fn json_of_kept_images(frame: &FrameParts) -> String {
    frame.kept_images.map_or_else(
        || "null".to_owned(),
        |counts| {
            format!(
                "[{},{},{},{}]",
                counts.drawn_again, counts.drawn_ahead, counts.only_composed, counts.bytes_kept
            )
        },
    )
}

fn json_of_summary(summary: &Summary) -> String {
    let parts: Vec<String> = summary
        .parts
        .iter()
        .map(|(name, spread)| json_of_spread(name, *spread))
        .collect();
    let causes: Vec<String> = summary
        .causes
        .iter()
        .map(|(cause, count)| format!("{}:{count}", json_string(cause)))
        .collect();
    let drawing = summary.drawing.map_or_else(
        || "\"drawing_ms\":null".to_owned(),
        |spread| json_of_spread("drawing_ms", spread),
    );
    format!(
        "{{\"frames\":{},\"seconds\":{},\"refresh_ms\":{},\"refresh_is_measured\":{},\
         \"frames_that_took_two_refreshes_or_more\":{},\"pauses\":{},\"pause_ms\":{},\"ticks\":{},\
         \"ticks_with_a_frame_wanted_and_none_presented\":{},\"ticks_with_no_frame_wanted\":{},\
         \"refreshes_the_display_link_skipped\":{},\"frames_by_cause\":{{{}}},\"parts\":{{{}}},{drawing},\
         \"frames_lost\":{}}}",
        summary.frames,
        json_number(summary.seconds),
        json_number(summary.refresh_ms),
        summary.refresh_is_measured,
        summary.two_refreshes_or_more,
        summary.pauses,
        json_number(PAUSE_MS),
        summary.ticks,
        summary.ticks_with_a_frame_wanted_and_none_presented,
        summary.ticks_with_no_frame_wanted,
        summary.refreshes_the_display_link_skipped,
        causes.join(","),
        parts.join(","),
        summary.frames_lost
    )
}

fn json_of_section(section: &Section, shortest_refresh_ms: f64) -> String {
    let frames: Vec<String> = section.frames.iter().map(json_of_frame).collect();
    let kept_images: Vec<String> = section.frames.iter().map(json_of_kept_images).collect();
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
        "{{\"label\":{},\"kind\":{},\"began_ms\":{},\"ended_ms\":{},\"summary\":{},\"frame_columns\":[{}],\
         \"frames\":[{}],\"kept_image_columns\":[{}],\"kept_images\":[{}],\"tick_columns\":[{}],\"ticks\":[{}],\"touches_at_ms\":[{}]}}",
        json_string(&section.label),
        json_string(section.kind.words()),
        json_number(section.span_ms.0),
        json_number(section.span_ms.1),
        json_of_summary(&summary_of(section, shortest_refresh_ms)),
        FRAME_COLUMNS.map(json_string).join(","),
        frames.join(","),
        KEPT_IMAGE_COLUMNS.map(json_string).join(","),
        kept_images.join(","),
        TICK_COLUMNS.map(json_string).join(","),
        ticks.join(","),
        touches.join(",")
    )
}

fn json_of_frame_budgets(measured: &FrameBudgetMeasurements) -> String {
    format!(
        "{{\"sections\":{},\"frames_finished\":{},\"frames_lost\":{},\"frames_unreported\":{},\
         \"drawing_ms_95_in_100\":{},\
         \"slowest_drawing_ms\":{},\"refreshes_wanting_a_frame\":{},\"refreshes_without_a_frame\":{}}}",
        measured.sections,
        measured.frames_finished,
        measured.frames_lost,
        measured.frames_unreported,
        json_number(measured.drawing_ms_at_share),
        json_number(measured.slowest_drawing_ms),
        measured.refreshes_wanting_a_frame,
        measured.refreshes_without_a_frame
    )
}

/// The JSON document of one post.
///
/// It holds `facts`, each a name with its value already as JSON, such as the device and the pass; `numbers`, such
/// as the footprints and the time from the program starting to its first frame ([`COLD_OPEN_NUMBER`]); what the app's
/// own sections show against the frame budgets; and `sections` with every frame and a summary of each, where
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
    fields.push(format!(
        "\"frame_budgets\":{}",
        json_of_frame_budgets(&frame_budget_measurements(sections, FRAME_BUDGET_SHARE))
    ));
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
        let app_part = summary
            .parts
            .iter()
            .find(|(name, _)| *name == "app_part_ms")
            .map_or([0.0; 3], |(_, spread)| *spread);
        let drawing = summary.drawing.map_or_else(String::new, |spread| {
            format!(
                "; drawing {:.1} ms ({:.1}, {:.1})",
                spread[0], spread[1], spread[2]
            )
        });
        let _ = writeln!(
            text,
            "{}: {} frames, {} took 2 refreshes or more of {:.1} ms; app part {:.1} ms ({:.1}, {:.1}){drawing}; of \
             {} ticks {} wanted a frame and got none, {} refreshes skipped",
            section.label,
            summary.frames,
            summary.two_refreshes_or_more,
            summary.refresh_ms,
            app_part[0],
            app_part[1],
            app_part[2],
            summary.ticks,
            summary.ticks_with_a_frame_wanted_and_none_presented,
            summary.refreshes_the_display_link_skipped
        );
    }
    text
}
