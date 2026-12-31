use std::path::Path;

use host_contract::HostAbilities;

use crate::script::scene::{HostKind, Scene, SceneLibrary, WhereItRuns, scripts_name_a_host_with};
use crate::script::{FailedRun, PassedOver, ScriptFailure, StepOrStart, read_lines, read_script};
use crate::watched_app::why_a_driven_window_does_not_run;

/// Where a script runs when the script driver is given it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DrivenPlace {
    /// A driven window runs it.
    DrivenWindow,
    /// Only the test host, or a window with other abilities, runs it, as its scene says.
    NotThisWindow,
    /// The window does not run it, for the reason given, and its scene does not say so.
    SceneDoesNotSay(String),
    /// It runs on several devices, which only the test host runs side by side.
    SeveralDevices,
}

/// Where the script in the file at `path` runs when a driven window with `abilities` is to run it, read from its
/// scene and steps without running it.
///
/// A scene says that this window does not run its script with another platform's host, a page of controls, several
/// devices, reduced motion, a time zone, a gesture value or `test host only`. A script passed over for a step only the test host takes,
/// or because no host a script can name has the window's abilities any more, is [`DrivenPlace::SceneDoesNotSay`].
///
/// A step that the window refuses only as the script runs, as some do on macOS, is not seen.
///
/// # Errors
///
/// Returns the failure of the first line that cannot be read, or of the file if it cannot be read.
pub fn driven_place_of_script_file(
    path: &Path,
    abilities: HostAbilities,
) -> Result<DrivenPlace, ScriptFailure> {
    let text = read_script(path)?;
    driven_place(&text, abilities).map_err(|failed| ScriptFailure {
        file: path.to_path_buf(),
        line: failed.failure.line,
        message: failed.failure.message,
        kept_library: failed.kept_library,
    })
}

fn driven_place(text: &str, abilities: HostAbilities) -> Result<DrivenPlace, FailedRun> {
    let (scene, _) = complete_scene(read_lines(text)?)?;
    Ok(match passed_over_by_other_hosts(&scene) {
        Some(PassedOver::SeveralDevices) => DrivenPlace::SeveralDevices,
        Some(PassedOver::PageOfControls | PassedOver::KeptOnTheTestHost) => {
            DrivenPlace::NotThisWindow
        }
        None => {
            let why_not = |host: &HostKind, step: Option<&str>| {
                why_a_driven_window_does_not_run(
                    &scene.host_state(*host),
                    abilities,
                    &host.words(),
                    step,
                )
            };
            let step = scene.test_host_step.as_deref();
            let Some(whys) = scene
                .hosts
                .iter()
                .map(|host| why_not(host, step))
                .collect::<Option<Vec<String>>>()
            else {
                return Ok(DrivenPlace::DrivenWindow);
            };
            let only_a_step_is_in_the_way =
                scene.hosts.iter().any(|host| why_not(host, None).is_none());
            if only_a_step_is_in_the_way || !scripts_name_a_host_with(abilities) {
                DrivenPlace::SceneDoesNotSay(whys.join("; "))
            } else {
                DrivenPlace::NotThisWindow
            }
        }
    })
}

/// Why a host other than the test host passes over a script with the scene, if it does.
pub fn passed_over_by_other_hosts(scene: &Scene) -> Option<PassedOver> {
    if matches!(scene.library, SceneLibrary::Controls(_)) {
        Some(PassedOver::PageOfControls)
    } else if scene.where_it_runs == WhereItRuns::TestHostOnly {
        Some(PassedOver::KeptOnTheTestHost)
    } else if scene.devices.is_empty() {
        None
    } else {
        Some(PassedOver::SeveralDevices)
    }
}

/// The scene the lines set, knowing the steps that follow it, with those steps and the first step's line.
pub fn complete_scene(
    mut lines: Vec<(usize, StepOrStart)>,
) -> Result<(Scene, SceneSteps), FailedRun> {
    let (first_line, StepOrStart::Start(scene_lines)) = lines.remove(0) else {
        unreachable!("the scene comes before the first step");
    };
    let mut scene = scene_lines.complete(first_line)?;
    for (_, step) in &lines {
        if let StepOrStart::Step(step, text) = step {
            scene.prepare_for(step, text);
        }
    }
    Ok((
        scene,
        SceneSteps {
            first_line,
            steps: lines,
        },
    ))
}

/// The steps that follow a scene, and the line of the first.
pub struct SceneSteps {
    pub first_line: usize,
    pub steps: Vec<(usize, StepOrStart)>,
}
