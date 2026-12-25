use std::path::Path;

use stored_images::StoredImageUpdate;

use crate::script::steps::{Expectation, Step};
use crate::script::{
    HowToRun, PagesOfControls, ScriptFailure, StepOrStart, read_lines, read_script, run_on,
    run_script, stored_images_of_script, test_host,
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
/// It runs with every kind of layer off when `NOTEBOOK_EVERY_LAYER_OFF` is set, as [`run_script_with_every_layer_off`] does, writing a line that
/// names a script passed over.
///
/// # Panics
///
/// Panics with the script's failure, naming its file, its line and where its library is kept, when it does not
/// pass.
pub fn assert_script_file_passes(path: &Path) {
    let every_layer_off = std::env::var_os(EVERY_LAYER_OFF_VARIABLE).is_some();
    let result = read_script(path).and_then(|text| {
        if every_layer_off {
            run_script_with_every_layer_off(path, &text)
        } else {
            run_script(path, &text).map(|()| RunWithEveryLayerOff::Taken)
        }
    });
    match result {
        Ok(RunWithEveryLayerOff::Taken) => {}
        Ok(RunWithEveryLayerOff::PassedOver) => println!(
            "{} is passed over: it expects something of the layer groups or of their kept images, and every kind of layer is off",
            path.display()
        ),
        Err(failure) => panic!("{}", failure.report()),
    }
}

/// Runs the script `text` on the test host, as [`run_script`] does, with every kind of layer off whatever its scene
/// says, so that everything its frames draw lies in no layer group.
///
/// A script with a step that expects something of the layer groups, or whose scene has the frames drawn from kept
/// images, is passed over, and the result says so.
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
            Self::Expect(Expectation::LayerGroupsCovering(_)) => true,
            Self::On { step, .. } => step.expects_layers(),
            Self::RepeatUntilNoFrame(steps) | Self::RepeatRounds(_, steps) => {
                steps.iter().any(Self::expects_layers)
            }
            _ => false,
        }
    }
}
