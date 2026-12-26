use host_ios::{FrameLayerDrawing, IosOptions, NotIos, SceneWatcher, run_measuring_layers};
use notebook_app::{FrameLayerSwitches, NotebookApp};
use notebook_measuring_build::{
    MeasuringOptions, layer_scenarios_scene_watcher, measuring_scene_watcher,
};
use notebook_test_support::TurningShape;

const LAYER_SCENARIOS_VARIABLE: &str = "NOTEBOOK_MEASURING_LAYER_SCENARIOS";

/// The switches of frame layers the program was started with.
pub struct LaunchLayerSwitches {
    switches: FrameLayerSwitches,
    words: String,
}

/// The switches among the program's arguments, which hold nothing else.
pub fn switches_of_the_launch() -> Result<LaunchLayerSwitches, String> {
    let given: Vec<_> = std::env::args_os().skip(1).collect();
    let words: Vec<_> = given.iter().map(|word| word.to_string_lossy()).collect();
    let words = words.join(" ");
    let (left, switches) = FrameLayerSwitches::taken_from_arguments(given)?;
    if left.is_empty() {
        Ok(LaunchLayerSwitches { switches, words })
    } else {
        Err(format!(
            "it takes only the switches {}, not {words}",
            FrameLayerSwitches::USAGE
        ))
    }
}

/// The switches as they were given, for the posts.
pub fn words_of(launch: &LaunchLayerSwitches) -> String {
    launch.words.clone()
}

/// The scene watcher of the pass over the scenarios of frame layers when the launch asks for it, or else of the app's
/// own pass.
pub fn scene_watcher_with(
    launch: &LaunchLayerSwitches,
    options: MeasuringOptions,
) -> Box<dyn SceneWatcher> {
    if std::env::var_os(LAYER_SCENARIOS_VARIABLE).is_none() {
        return measuring_scene_watcher(options);
    }
    let layers_off = launch.switches.layers_off;
    let mut shape = None;
    layer_scenarios_scene_watcher(
        options,
        Box::new(move |still| {
            shape
                .get_or_insert_with(|| TurningShape::on_a_screen_like(still, layers_off))
                .turned_over(still)
        }),
    )
}

/// Runs `app` with the kinds of layer off that the switches name, drawn as they say.
pub fn run_with(launch: &LaunchLayerSwitches, app: NotebookApp, options: IosOptions) -> NotIos {
    let switches = launch.switches;
    run_measuring_layers(
        app.with_layers_off(switches.layers_off),
        options,
        FrameLayerDrawing::of_switches(switches.straight_through, switches.band_length),
    )
}
