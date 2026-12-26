use super::logs::{FRAME_FINISHED, FRAMES_LOST, Log, PresentedFrame, WallClockStretch};
use super::statistics::Sorted;

/// The line before a scenario's measured frames, which `measure-layer-scenarios` writes too.
pub const SCENARIO_STARTED: &str = "scenario started";
/// The line after a scenario's measured frames, which `measure-layer-scenarios` writes too.
pub const SCENARIO_STOPPED: &str = "scenario stopped";

const INPUT_NOT_GIVEN: &str = "input not given";
const FEWEST_FRAMES: usize = 100;

/// The frames of one run of a scenario of frame layers, all drawn on the graphics card.
pub struct ScenarioFrames {
    /// The frames measured, which started between [`SCENARIO_STARTED`] and [`SCENARIO_STOPPED`].
    pub measured: Vec<PresentedFrame>,
    /// The most bytes kept after any frame up to the scenario's end, or none when nothing was kept.
    pub most_bytes_kept: Option<f64>,
}

impl ScenarioFrames {
    /// Reads them from the run's log, refusing one that the software driver drew, that lost a frame, whose
    /// window was not given an input or that has too few frames.
    pub fn read(log: &Log) -> Result<Self, String> {
        let stretch = WallClockStretch::between(log, SCENARIO_STARTED, SCENARIO_STOPPED)?;
        let presented = log.presented_frames()?;
        let measured: Vec<PresentedFrame> = presented
            .iter()
            .copied()
            .filter(|frame| stretch.holds(frame.started_at()))
            .collect();
        let refused = |why: &str| Err(format!("{} has {why}", log.path().display()));
        if measured.iter().any(|frame| frame.on_software_driver) {
            return refused("frames the software driver drew in place of the graphics card");
        }
        let some_never_finished = log.has(FRAME_FINISHED)
            && (measured.iter()).any(|frame| frame.drawing_to_finished.is_none());
        if log.has(FRAMES_LOST) || some_never_finished {
            return refused("frames the graphics card never reported finishing");
        }
        if log.has(INPUT_NOT_GIVEN) {
            return refused("an input the window was not given");
        }
        if measured.len() < FEWEST_FRAMES {
            return refused(&format!(
                "{} frames in its scenario, fewer than {FEWEST_FRAMES}",
                measured.len()
            ));
        }
        Ok(Self {
            measured,
            most_bytes_kept: presented
                .iter()
                .filter(|frame| !stretch.stopped_before(frame.presented_at))
                .filter_map(|frame| frame.bytes_kept)
                .max_by(f64::total_cmp),
        })
    }

    /// How long drawing each measured frame took, the main thread and the graphics card together, in milliseconds: to the
    /// card's finishing it where the log says when.
    pub fn drawings(&self) -> Sorted {
        Sorted::new(
            self.measured
                .iter()
                .map(PresentedFrame::whole_drawing)
                .collect(),
        )
    }
}
