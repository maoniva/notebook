use std::fmt;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};

mod block_lines;
mod clipboard_steps;
mod controls_run;
mod described_steps;
mod devices_run;
mod drawn_again_steps;
mod drawn_blocks;
mod drawn_fills;
mod drawn_frames;
mod drawn_in_steps;
mod expectations;
mod focus_ring_checks;
mod generated_run;
mod generated_undo_run;
mod haptic_steps;
mod input_method_steps;
mod key_steps;
mod launch_time;
mod library_file_saves;
mod library_names;
mod list_drag_steps;
mod menu_bar_steps;
mod mouse_button_steps;
mod mouse_leave_and_cancel_steps;
mod mouse_phase;
mod platform_steps;
mod pointer_place;
mod recorded_storage;
mod repeat_steps;
mod run;
mod saving_steps;
mod scene;
mod script_host;
mod scripted_sync;
mod scroller_steps;
mod sidebar_steps;
mod slot_steps;
mod steps;
mod steps_only_the_test_host_takes;
mod sync_steps;
mod toolbar_steps;
mod touch_steps;
mod window_steps;
mod words;
mod written_library;

use host_contract::HostState;
use host_test::TestHost;
use notebook_app::NotebookApp;

use crate::scratch_folder::worktree_scratch_folder;
use crate::script::controls_run::ControlsRun;
use crate::script::run::{RunPlace, ScriptRun};
use crate::script::scene::{Scene, SceneLibrary, SceneLines, WhereItRuns, is_scene_line};
use crate::script::steps::{Step, read_step};
use crate::script::sync_steps::SyncStep;
use crate::script::words::split_into_words;
use host_test_apps::ControlsPage;
use stored_images::{StoredImageUpdate, StoredImages};

pub use crate::script::generated_run::{GeneratedRun, GeneratedRunFailure, shortest_failing};
pub use crate::script::generated_undo_run::{GeneratedUndoRun, GeneratedUndoRunFailure};
pub use crate::script::input_method_steps::InputMethodInput;
pub use crate::script::library_file_saves::{save_note_order, save_viewport_anchor};
pub use crate::script::mouse_leave_and_cancel_steps::MouseLeaveOrCancel;
pub use crate::script::mouse_phase::{ButtonGoing, MousePhase};
pub use crate::script::recorded_storage::start_storage_that_answers_at_once;
pub use crate::script::script_host::ScriptHost;
pub use crate::script::slot_steps::LaidSlots;

/// Opens the host a script runs against, or gives `None` when the script is not run under that host here.
///
/// It is given the app, the state one of the script's hosts reports, that host in the script's words, such as
/// `linux desktop`, and the script's first step that only the test host can take, in the script's words, such as
/// `window grows never`, and says why when it cannot open the host.
pub type OpenScriptHost<'a> = dyn FnMut(NotebookApp, HostState, &str, Option<&str>) -> Result<Option<Box<dyn ScriptHost>>, String>
    + 'a;

/// A script that did not pass: its file, the line that failed, what differed, and the library it left.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScriptFailure {
    /// The script's file.
    pub file: PathBuf,
    /// The line that failed, counted from 1.
    pub line: usize,
    /// What differed from what the line expects, or why the line could not be taken.
    pub message: String,
    /// The library file the app had open when a step failed, kept on disk to be looked at. A script that fails
    /// before the app is launched leaves none.
    pub kept_library: Option<PathBuf>,
}

impl ScriptFailure {
    /// The failure as [`fmt::Display`] gives it, with a second line saying where the library is kept, if it is.
    #[must_use]
    pub fn report(&self) -> String {
        self.kept_library.as_ref().map_or_else(
            || self.to_string(),
            |library| {
                format!(
                    "{self}\nthe script's library is kept at {}",
                    library.display()
                )
            },
        )
    }
}

impl fmt::Display for ScriptFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}: {}", self.file.display(), self.line, self.message)
    }
}

impl std::error::Error for ScriptFailure {}

#[derive(Debug)]
struct Failure {
    line: usize,
    message: String,
}

/// Runs the script in the file at `path` on the test host.
///
/// # Errors
///
/// Returns the failure of the first line that is not met, or of the file if it cannot be read.
pub fn run_script_file(path: &Path) -> Result<(), ScriptFailure> {
    let text = read_script(path)?;
    run_script(path, &text)
}

/// Runs the script in the file at `path` on the host `open_host` opens.
///
/// # Errors
///
/// Returns the failure of the first line that is not met, or of the file if it cannot be read.
pub fn run_script_file_on(
    path: &Path,
    open_host: &mut OpenScriptHost<'_>,
) -> Result<Option<PassedOver>, ScriptFailure> {
    let text = read_script(path)?;
    run_script_on(path, &text, open_host)
}

fn read_script(path: &Path) -> Result<String, ScriptFailure> {
    std::fs::read_to_string(path).map_err(|error| ScriptFailure {
        file: path.to_path_buf(),
        line: 0,
        message: format!("the script cannot be read: {error}"),
        kept_library: None,
    })
}

/// Runs the script `text` on the test host, as if it were the file at `path`.
///
/// Failures name that file, and its stored images are in the folder `stored-images` beside it.
/// `docs/design/scripts.md` gives the format.
///
/// # Errors
///
/// Returns the failure of the first line that is not met.
pub fn run_script(path: &Path, text: &str) -> Result<(), ScriptFailure> {
    run_script_with_stored_image_update(path, text, StoredImageUpdate::from_environment())
}

/// Runs the script `text` on the test host, as [`run_script`] does, writing its stored images in place of comparing
/// them when `update` names it, as `UPDATE_STORED_IMAGES` does for [`run_script`].
///
/// # Errors
///
/// Returns the failure of the first line that is not met.
pub fn run_script_with_stored_image_update(
    path: &Path,
    text: &str,
    update: StoredImageUpdate,
) -> Result<(), ScriptFailure> {
    run_on(
        path,
        text,
        &mut |app, state, _, _| Ok(Some(test_host(app, state))),
        &HowToRun {
            pages: PagesOfControls::OnTheTestHost,
            stored_images: stored_images_of_script(path, update),
        },
    )
    .map(|_| ())
}

/// Runs the script `text` on the host `open_host` opens, as if it were the file at `path`, as [`run_script`] does
/// on the test host.
///
/// A script whose scene names a page of controls runs only on the test host, against the kit's test app, and so
/// does a script of several devices; each is passed over here, and the result says which.
///
/// # Errors
///
/// Returns the failure of the first line that is not met.
pub fn run_script_on(
    path: &Path,
    text: &str,
    open_host: &mut OpenScriptHost<'_>,
) -> Result<Option<PassedOver>, ScriptFailure> {
    let how = HowToRun {
        pages: PagesOfControls::PassedOver,
        stored_images: stored_images_of_script(path, StoredImageUpdate::from_environment()),
    };
    run_on(path, text, open_host, &how)
}

/// The stored images of the script in `script_file`, writing a frame unlike its stored image under this checkout's
/// own scratch folder.
pub fn stored_images_of_script(script_file: &Path, update: StoredImageUpdate) -> StoredImages {
    StoredImages::of_script(script_file, update)
        .drawing_unlike_frames_in(worktree_scratch_folder().join(DRAWN_IMAGES_AREA))
}

const DRAWN_IMAGES_AREA: &str = "drawn-images";

/// Why a host other than the test host passed over a script without opening a host for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PassedOver {
    /// The scene names a page of the kit's controls, which only the test host shows.
    PageOfControls,
    /// The scene names several devices, which only the test host runs side by side.
    SeveralDevices,
    /// The scene keeps the script on the test host, as for a scroll too long for a real window.
    KeptOnTheTestHost,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PagesOfControls {
    OnTheTestHost,
    PassedOver,
}

struct HowToRun {
    pages: PagesOfControls,
    stored_images: StoredImages,
}

fn run_on(
    path: &Path,
    text: &str,
    open_host: &mut OpenScriptHost<'_>,
    how: &HowToRun,
) -> Result<Option<PassedOver>, ScriptFailure> {
    run_lines(text, &how.stored_images, open_host, how.pages).map_err(|failed| ScriptFailure {
        file: path.to_path_buf(),
        line: failed.failure.line,
        message: failed.failure.message,
        kept_library: failed.kept_library,
    })
}

/// Runs the script in the file at `path`, as one test of the test program that runs every script.
///
/// # Panics
///
/// Panics with the script's failure, naming its file, its line and where its library is kept, when it does not
/// pass.
pub fn assert_script_file_passes(path: &Path) {
    if let Err(failure) = run_script_file(path) {
        panic!("{}", failure.report());
    }
}

fn test_host(app: NotebookApp, state: HostState) -> Box<dyn ScriptHost> {
    Box::new(TestHost::new(app, state))
}

#[derive(Debug)]
struct FailedRun {
    failure: Failure,
    kept_library: Option<PathBuf>,
}

impl From<Failure> for FailedRun {
    fn from(failure: Failure) -> Self {
        Self {
            failure,
            kept_library: None,
        }
    }
}

fn run_lines(
    text: &str,
    stored_images: &StoredImages,
    open_host: &mut OpenScriptHost<'_>,
    pages: PagesOfControls,
) -> Result<Option<PassedOver>, FailedRun> {
    let mut scene = Some(SceneLines::default());
    let mut steps = Vec::new();
    let mut last_line = 0;
    for (line, line_text) in (1..).zip(text.lines()) {
        last_line = line;
        let line_text = line_text.trim();
        if line_text.is_empty() || line_text.starts_with('#') {
            continue;
        }
        let failure = |message: String| Failure { line, message };
        let words = split_into_words(line_text).map_err(failure)?;
        if let Some(scene_lines) = scene.as_mut().filter(|_| is_scene_line(&words)) {
            scene_lines.read(line, &words).map_err(failure)?;
            continue;
        }
        let step = match read_step(&words) {
            Some(step) => step.map_err(failure)?,
            None if is_scene_line(&words) => {
                return Err(failure(format!(
                    "\"{line_text}\" sets the scene, which ends at the first step"
                ))
                .into());
            }
            None => return Err(failure(format!("\"{line_text}\" is not a step")).into()),
        };
        if let Some(scene_lines) = scene.take() {
            steps.push((line, StepOrStart::Start(scene_lines)));
        }
        steps.push((line, StepOrStart::Step(step, line_text.to_owned())));
    }
    if let Some(scene_lines) = scene {
        scene_lines.complete(last_line)?;
        return Err(Failure {
            line: last_line,
            message: "the script has no steps".to_owned(),
        }
        .into());
    }
    take_steps(steps, stored_images, open_host, pages)
}

#[derive(Debug)]
enum StepOrStart {
    Start(SceneLines),
    Step(Step, String),
}

fn take_steps(
    mut steps: Vec<(usize, StepOrStart)>,
    stored_images: &StoredImages,
    open_host: &mut OpenScriptHost<'_>,
    pages: PagesOfControls,
) -> Result<Option<PassedOver>, FailedRun> {
    let (line, StepOrStart::Start(scene_lines)) = steps.remove(0) else {
        unreachable!("the scene comes before the first step");
    };
    let mut scene = scene_lines.complete(line)?;
    if let SceneLibrary::Controls(page) = scene.library {
        if pages == PagesOfControls::PassedOver {
            return Ok(Some(PassedOver::PageOfControls));
        }
        return take_steps_on_a_page(&scene, page, line, &steps)
            .map(|()| None)
            .map_err(FailedRun::from);
    }
    if scene.where_it_runs == WhereItRuns::TestHostOnly && pages == PagesOfControls::PassedOver {
        return Ok(Some(PassedOver::KeptOnTheTestHost));
    }
    scene.test_host_step = steps.iter().find_map(|(_, step)| match step {
        StepOrStart::Step(step, text) if step.only_the_test_host_takes() => Some(text.clone()),
        StepOrStart::Step(..) | StepOrStart::Start(_) => None,
    });
    scene.sync_engine_scripted |= steps.iter().any(|(_, step)| {
        matches!(
            step,
            StepOrStart::Step(Step::Sync(SyncStep::RemoteChangePutsText { .. }), _)
        )
    });
    if !scene.devices.is_empty() {
        if pages == PagesOfControls::PassedOver {
            return Ok(Some(PassedOver::SeveralDevices));
        }
        return take_steps_on_devices(&scene, stored_images, open_host, &steps).map(|()| None);
    }
    let several_hosts = scene.hosts.len() > 1;
    for host in &scene.hosts {
        let Some(mut run) = ScriptRun::start(&scene, *host, stored_images, open_host)? else {
            continue;
        };
        if let Err(failure) = take_every_step(&mut run, line, &steps) {
            return Err(FailedRun {
                failure: Failure {
                    line: failure.line,
                    message: if several_hosts {
                        format!("on {}: {}", host.words(), failure.message)
                    } else {
                        failure.message
                    },
                },
                kept_library: Some(run.keep_library()),
            });
        }
    }
    Ok(None)
}

fn take_steps_on_devices(
    scene: &Scene,
    stored_images: &StoredImages,
    open_host: &mut OpenScriptHost<'_>,
    steps: &[(usize, StepOrStart)],
) -> Result<(), FailedRun> {
    let steps: Vec<(usize, &Step, &str)> = steps
        .iter()
        .filter_map(|(line, step)| match step {
            StepOrStart::Step(step, text) => Some((*line, step, text.as_str())),
            StepOrStart::Start(_) => None,
        })
        .collect();
    for host in &scene.hosts {
        let place = RunPlace {
            host: *host,
            stored_images,
        };
        devices_run::take_steps_on_devices(scene, place, open_host, &steps).map_err(
            |(failure, kept_library)| FailedRun {
                failure,
                kept_library,
            },
        )?;
    }
    Ok(())
}

fn take_steps_on_a_page(
    scene: &Scene,
    page: ControlsPage,
    first_line: usize,
    steps: &[(usize, StepOrStart)],
) -> Result<(), Failure> {
    let several_hosts = scene.hosts.len() > 1;
    for host in &scene.hosts {
        let mut run = ControlsRun::start(scene, page, *host);
        let mut last_line = first_line;
        let on_host = |message: String| {
            if several_hosts {
                format!("on {}: {message}", host.words())
            } else {
                message
            }
        };
        for (line, step) in steps {
            let StepOrStart::Step(step, _) = step else {
                unreachable!("only the first entry starts the run");
            };
            last_line = *line;
            caught(|| run.take(step)).map_err(|message| Failure {
                line: *line,
                message: on_host(message),
            })?;
        }
        caught(|| run.finish()).map_err(|message| Failure {
            line: last_line,
            message: on_host(format!("after the last step, {message}")),
        })?;
    }
    Ok(())
}

fn take_every_step(
    run: &mut ScriptRun,
    first_line: usize,
    steps: &[(usize, StepOrStart)],
) -> Result<(), Failure> {
    let mut last_line = first_line;
    for (line, step) in steps {
        let (line, StepOrStart::Step(step, text)) = (*line, step) else {
            unreachable!("only the first entry starts the run");
        };
        last_line = line;
        caught(|| run.take(line, text, step)).map_err(|message| Failure { line, message })?;
    }
    caught(|| run.finish()).map_err(|message| Failure {
        line: last_line,
        message: format!("after the last step, {message}"),
    })
}

fn caught(take: impl FnOnce() -> Result<(), String>) -> Result<(), String> {
    catch_unwind(AssertUnwindSafe(take))
        .unwrap_or_else(|panic| Err(format!("the app panicked: {}", panic_message(&*panic))))
}

fn panic_message(panic: &(dyn std::any::Any + Send)) -> String {
    panic
        .downcast_ref::<String>()
        .cloned()
        .or_else(|| {
            panic
                .downcast_ref::<&str>()
                .map(|message| (*message).to_owned())
        })
        .unwrap_or_else(|| "a panic without a message".to_owned())
}
