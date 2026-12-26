//! Draws one scenario of frame layers on the graphics card, off the screen, as an iPhone shows it, for `cargo xtask
//! layer-scenarios`: `measure-layer-scenarios <strip-pan|spinner> <library-file>`, and the switches of frame layers.
//!
//! It writes a frame log to standard output, as `docs/design/frame-layers.md` describes one: for each frame the app's part
//! and the drawing, the main thread and the graphics card together, and what the frame did with the kept images. The
//! frames measured lie between the lines `scenario started` and `scenario stopped`.

use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Instant;

use drawing::{DisplayList, FrameSize, KeptImageCounts};
use drawing_skia::{BandLength, CardChoice, LayerGroupDrawing, OffScreenDrawing};
use geometry::Scale;
use host_shared::FrameLog;
use notebook_app::{FrameLayerSwitches, program_words_or_usage};
use notebook_test_support::{
    LayerScenario, LayerScenarioRenderer, LayerScenarioRun, run_layer_scenario,
};

const ROUNDS: u16 = 4;

fn main() -> ExitCode {
    let usage = format!(
        "usage: measure-layer-scenarios <strip-pan|spinner> <library-file> {}",
        FrameLayerSwitches::USAGE
    );
    let mut words = std::env::args().skip(1).collect();
    let switches = match FrameLayerSwitches::take_from(&mut words) {
        Ok(switches) => switches,
        Err(why) => {
            eprintln!("{why}; {usage}");
            return ExitCode::from(2);
        }
    };
    let arguments = match program_words_or_usage(words, &[], &usage) {
        Ok(arguments) => arguments,
        Err(code) => return code,
    };
    let [name, library_file] = arguments.as_slice() else {
        eprintln!("{usage}");
        return ExitCode::from(2);
    };
    let Some((_, scenario)) = LayerScenario::NAMES.iter().find(|(named, _)| named == name) else {
        eprintln!("{usage}");
        return ExitCode::from(2);
    };
    let run = LayerScenarioRun {
        scenario: *scenario,
        library_file: PathBuf::from(library_file),
        layers_off: switches.layers_off,
        rounds: ROUNDS,
    };
    match draw_on_the_graphics_card(&run, switches) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("measure-layer-scenarios: {message}");
            ExitCode::FAILURE
        }
    }
}

fn draw_on_the_graphics_card(
    run: &LayerScenarioRun,
    switches: FrameLayerSwitches,
) -> Result<(), String> {
    let mut drawing = OffScreenDrawing::new(CardChoice::GraphicsCard)?;
    drawing.set_layer_group_drawing(if switches.straight_through {
        LayerGroupDrawing::StraightThrough
    } else {
        LayerGroupDrawing::FromKeptImages
    });
    if let Some(points) = switches.band_length {
        drawing.set_band_length(BandLength { points });
    }
    let mut frame_log = FrameLog::writing_to(Instant::now(), Box::new(std::io::stdout()));
    frame_log.happening(
        "graphics card",
        &format!("device={:?}", drawing.device_name()),
    );
    run_layer_scenario(run, &mut OnTheGraphicsCard(drawing), &mut frame_log)
}

struct OnTheGraphicsCard(OffScreenDrawing);

impl LayerScenarioRenderer for OnTheGraphicsCard {
    fn draw(
        &mut self,
        stretches: &[DisplayList],
        scale: Scale,
        size: FrameSize,
    ) -> Result<(), String> {
        self.0.draw_stretches(stretches, scale, size).map(|_| ())
    }

    fn kept_image_counts(&self) -> Option<KeptImageCounts> {
        self.0.kept_image_counts()
    }
}
