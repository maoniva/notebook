use host_ios::{IosOptions, NotIos, SceneWatcher, run};
use notebook_app::NotebookApp;
use notebook_measuring_build::{MeasuringOptions, measuring_scene_watcher};

/// The switches of frame layers in a build without the feature `layer-switches`, which takes none.
pub struct LaunchLayerSwitches;

/// No switch, whatever the program's arguments are.
#[expect(
    clippy::unnecessary_wraps,
    reason = "the build with the switches refuses a launch that names an unknown one"
)]
pub const fn switches_of_the_launch() -> Result<LaunchLayerSwitches, String> {
    Ok(LaunchLayerSwitches)
}

/// No switch, for the posts.
pub const fn words_of(_switches: &LaunchLayerSwitches) -> String {
    String::new()
}

/// The scene watcher of the app's own pass.
pub fn scene_watcher_with(
    _switches: &LaunchLayerSwitches,
    options: MeasuringOptions,
) -> Box<dyn SceneWatcher> {
    measuring_scene_watcher(options)
}

/// Runs `app` as the app itself is run.
pub fn run_with(_switches: &LaunchLayerSwitches, app: NotebookApp, options: IosOptions) -> NotIos {
    run(app, options)
}
