use std::io::Write;
use std::path::Path;
use std::time::{Duration, Instant};

#[cfg(any(feature = "vulkan", feature = "graphite-vulkan"))]
use drawing_skia::CardChoice;
use drawing_skia::{OffScreenDrawing, OffScreenFrameTimes};
use notebook_app::STARTER_LIBRARY_FILE_NAME;
use notebook_store::app_data_folders_holding;

use crate::real_frame::{ComparedView, RealFrame, real_frame};

/// Draws the app's real frame of `library_file` in each view with the build's engine, `frames` times after a first
/// frame, and writes a report of the times to `report`.
///
/// The report's first line names the engine and the device. For each view a line names it, its size and how many
/// display items its frame holds, and three lines follow: the time making the engine's context took, the first
/// frame's times, and the median and the 95th of 100 of the later frames' times.
///
/// # Errors
///
/// Refuses `library_file` when it lies in a protected data folder, such as the app's own, which holds the owner's
/// real notes; returns what failed when storage could not start, the graphics card cannot draw, or `report` cannot
/// be written.
pub fn compare_engine(
    library_file: &Path,
    frames: usize,
    report: &mut dyn Write,
) -> Result<(), String> {
    if let Some(folder) = app_data_folders_holding(library_file).first() {
        return Err(format!(
            "{} lies in {folder}, a protected data folder, where the Graphite comparison opens no library",
            library_file.display()
        ));
    }
    let mut device_named = false;
    for view in ComparedView::ALL {
        let frame = real_frame(library_file, view)?;
        let started = Instant::now();
        let mut drawing = off_screen_drawing()?;
        let context_time = started.elapsed();
        if !device_named {
            writeln!(
                report,
                "engine={} device=\"{}\"",
                OffScreenDrawing::ENGINE,
                drawing.device_name()
            )
            .map_err(|error| error.to_string())?;
            device_named = true;
        }
        let times = ViewTimes {
            context: context_time,
            first: draw(&mut drawing, &frame)?,
            later: (0..frames)
                .map(|_| draw(&mut drawing, &frame))
                .collect::<Result<Vec<_>, _>>()?,
        };
        write_view(report, view, &frame, &times).map_err(|error| error.to_string())?;
    }
    Ok(())
}

const STARTER_LIBRARY_COPY_FILE_NAME: &str = "graphite-comparison.sqlite";

/// Runs [`compare_engine`] on a copy, in the temporary folder, of the starter library beside the running program,
/// as an app bundle carries it: the measuring build's section of the comparison.
///
/// # Errors
///
/// Returns what failed when the starter library cannot be copied, or what [`compare_engine`] returns.
pub fn compare_engine_on_starter_library(
    frames: usize,
    report: &mut dyn Write,
) -> Result<(), String> {
    let program = std::env::current_exe().map_err(|error| error.to_string())?;
    let starter_library = program
        .parent()
        .ok_or("the program is in no folder")?
        .join(STARTER_LIBRARY_FILE_NAME);
    let copy = std::env::temp_dir().join(STARTER_LIBRARY_COPY_FILE_NAME);
    std::fs::copy(&starter_library, &copy)
        .map_err(|error| format!("cannot copy {}: {error}", starter_library.display()))?;
    let compared = compare_engine(&copy, frames, report);
    let _copy_already_gone_is_no_failure = std::fs::remove_file(&copy);
    compared
}

#[cfg(any(feature = "vulkan", feature = "graphite-vulkan"))]
fn off_screen_drawing() -> Result<OffScreenDrawing, String> {
    OffScreenDrawing::new(CardChoice::GraphicsCard)
}

#[cfg(any(feature = "metal", feature = "graphite-metal"))]
fn off_screen_drawing() -> Result<OffScreenDrawing, String> {
    OffScreenDrawing::new()
}

fn draw(drawing: &mut OffScreenDrawing, frame: &RealFrame) -> Result<OffScreenFrameTimes, String> {
    drawing.draw(&frame.display_list, frame.scale, frame.size)
}

struct ViewTimes {
    context: Duration,
    first: OffScreenFrameTimes,
    later: Vec<OffScreenFrameTimes>,
}

fn write_view(
    report: &mut dyn Write,
    view: ComparedView,
    frame: &RealFrame,
    times: &ViewTimes,
) -> std::io::Result<()> {
    let (first, later) = (times.first, &times.later);
    writeln!(
        report,
        "view={} size={}x{} scale={} display_items={}",
        view.name(),
        frame.size.width,
        frame.size.height,
        frame.scale.0,
        frame.display_list.items().len()
    )?;
    writeln!(report, "context: ms={}", milliseconds(times.context))?;
    writeln!(
        report,
        "first frame: main_thread_ms={} graphics_card_ms={} whole_ms={}",
        milliseconds(first.main_thread),
        milliseconds(first.graphics_card),
        milliseconds(first.main_thread + first.graphics_card)
    )?;
    let main_thread = Spread::of(later.iter().map(|times| times.main_thread));
    let graphics_card = Spread::of(later.iter().map(|times| times.graphics_card));
    let whole = Spread::of(
        later
            .iter()
            .map(|times| times.main_thread + times.graphics_card),
    );
    writeln!(
        report,
        "{} frames: main_thread_ms={} main_thread_95th_ms={} graphics_card_ms={} graphics_card_95th_ms={} \
         whole_ms={} whole_95th_ms={}",
        later.len(),
        milliseconds(main_thread.median),
        milliseconds(main_thread.ninety_fifth),
        milliseconds(graphics_card.median),
        milliseconds(graphics_card.ninety_fifth),
        milliseconds(whole.median),
        milliseconds(whole.ninety_fifth)
    )
}

struct Spread {
    median: Duration,
    ninety_fifth: Duration,
}

impl Spread {
    fn of(times: impl Iterator<Item = Duration>) -> Self {
        let mut sorted: Vec<Duration> = times.collect();
        sorted.sort_unstable();
        let at = |per_hundred: usize| {
            sorted
                .get((sorted.len() * per_hundred / 100).min(sorted.len().saturating_sub(1)))
                .copied()
                .unwrap_or_default()
        };
        Self {
            median: at(50),
            ninety_fifth: at(95),
        }
    }
}

fn milliseconds(time: Duration) -> String {
    format!("{:.3}", time.as_secs_f64() * 1000.0)
}
