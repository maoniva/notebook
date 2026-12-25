use std::path::Path;

use stored_images::StoredImageUpdate;

use crate::script::steps::{Expectation, Step};
use crate::script::{
    HowToRun, PagesOfControls, ScriptFailure, StepOrStart, read_lines, read_script, run_on,
    run_script_file, stored_images_of_script, test_host,
};

const EVERY_LAYER_OFF_VARIABLE: &str = "NOTEBOOK_EVERY_LAYER_OFF";

/// What became of a script run with every kind of layer off.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunWithEveryLayerOff {
    /// Every step was taken and met.
    Taken,
    /// None was, since the script expects something of the layer groups, or of the images kept of them.
    PassedOver,
}

/// Runs the script in the file at `path`, as one test of the test program that runs every script.
///
/// It runs with every kind of layer off when `NOTEBOOK_EVERY_LAYER_OFF` is set, as
/// [`run_script_with_every_layer_off`] does, writing a line that names a script passed over.
///
/// # Panics
///
/// Panics with the script's failure, naming its file, its line and where its library is kept, when it does not
/// pass.
pub fn assert_script_file_passes(path: &Path) {
    let result = if std::env::var_os(EVERY_LAYER_OFF_VARIABLE).is_some() {
        run_script_file_with_every_layer_off(path)
    } else {
        run_script_file(path)
    };
    if let Err(failure) = result {
        panic!("{}", failure.report());
    }
}

fn run_script_file_with_every_layer_off(path: &Path) -> Result<(), ScriptFailure> {
    let text = read_script(path)?;
    if run_script_with_every_layer_off(path, &text)? == RunWithEveryLayerOff::PassedOver {
        println!(
            "{} is passed over with every kind of layer off: it expects something of the layer groups or of their \
             kept images",
            path.display()
        );
    }
    Ok(())
}

/// Runs the script `text` on the test host, as [`crate::run_script`] does, with every kind of layer off
/// whatever its scene says, so that everything its frames draw lies in no layer group.
///
/// A script with a step that expects something of the layer groups or their kept images, or whose scene has the frames
/// drawn from kept images, is passed over, and the result says so.
///
/// # Errors
///
/// Returns the failure of the first line that is not met.
pub fn run_script_with_every_layer_off(
    path: &Path,
    text: &str,
) -> Result<RunWithEveryLayerOff, ScriptFailure> {
    if read_lines(text).is_ok_and(|lines| expects_layers(&lines)) {
        return Ok(RunWithEveryLayerOff::PassedOver);
    }
    run_on(
        path,
        text,
        &mut |app, state, _, _| Ok(Some(test_host(app, state))),
        &HowToRun {
            pages: PagesOfControls::OnTheTestHost,
            every_layer_off: true,
            stored_images: stored_images_of_script(path, StoredImageUpdate::default()),
        },
    )
    .map(|_| RunWithEveryLayerOff::Taken)
}

fn expects_layers(steps: &[(usize, StepOrStart)]) -> bool {
    steps.iter().any(|(_, step)| match step {
        StepOrStart::Step(step, _) => step.expects_layers(),
        StepOrStart::Start(scene) => scene.draws_from_kept_images(),
    })
}

impl Step {
    fn expects_layers(&self) -> bool {
        match self {
            Self::Expect(expectation) => expectation.is_about_layers(),
            Self::On { step, .. } => step.expects_layers(),
            Self::RepeatUntilNoFrame(steps) | Self::RepeatRounds(_, steps) => {
                steps.iter().any(Self::expects_layers)
            }
            _ => false,
        }
    }
}

impl Expectation {
    const fn is_about_layers(&self) -> bool {
        match self {
            Self::LayerGroupsCovering(_) | Self::KeptImagesDrawnAgain(_) => true,
            Self::Frame
            | Self::NoFrame
            | Self::Outcome(_)
            | Self::ViewportOffset(_)
            | Self::TextSize(_)
            | Self::BlockTops(_)
            | Self::ListNumbers(_)
            | Self::NoteDates(_)
            | Self::FrameLike(_)
            | Self::SameFrameDrawnAgain
            | Self::OverSelectionLike(_)
            | Self::Slots(_)
            | Self::Surfaces(_)
            | Self::Bounce(_)
            | Self::NoDrift
            | Self::Caret(_)
            | Self::BlocksLoaded(..)
            | Self::OnlyBlocksLoaded(..)
            | Self::NoBlockLoadedTwice
            | Self::AppearanceAsked(_)
            | Self::Selection { .. }
            | Self::CaretDrawn(_)
            | Self::PointerShape(_)
            | Self::NoteBlocks { .. }
            | Self::NoteBlockIds { .. }
            | Self::ComposingRange(_)
            | Self::InputText(_)
            | Self::CaretRectAnswered { .. }
            | Self::SelectionRectsAnswered(_)
            | Self::FillsDrawn(..)
            | Self::NoFillDrawn(_)
            | Self::DrawnIn(_)
            | Self::NoteCount(_)
            | Self::PaperInPlaceOfBlocks(_)
            | Self::ListDrag(_)
            | Self::NoteBlockCount(..)
            | Self::Control(..)
            | Self::ControlInk(..)
            | Self::DevicePixels { .. }
            | Self::NotebookHeight(_)
            | Self::BlocksDrawn
            | Self::Haptics(_)
            | Self::DrawnAgain(_)
            | Self::NoBlockDrawnAgain
            | Self::ActionsApplied(_)
            | Self::Saving(_)
            | Self::Setting(_)
            | Self::Window(_) => false,
        }
    }
}
