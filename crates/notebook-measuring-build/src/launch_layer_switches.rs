use std::ffi::OsString;

use host_ios::{FrameLayerDrawing, IosOptions, NotIos, SceneWatcher, run_measuring_layers};
use notebook_app::{FrameLayerSwitches, NotebookApp};
use notebook_test_support::TurningShape;

use crate::{MeasuringOptions, layer_scenarios_scene_watcher, measuring_scene_watcher};

const LAYER_SCENARIOS_VARIABLE: &str = "NOTEBOOK_MEASURING_LAYER_SCENARIOS";

/// The switches of frame layers the measuring build was launched with.
#[derive(Clone, Debug)]
pub struct LaunchLayerSwitches {
    switches: FrameLayerSwitches,
    words: String,
}

impl LaunchLayerSwitches {
    /// The switches among `arguments`, the launch's without the program's name, which may hold nothing else.
    ///
    /// # Errors
    ///
    /// Says which arguments are no switch of frame layers, or what is wrong with one.
    pub fn among(arguments: Vec<OsString>) -> Result<Self, String> {
        let words: Vec<_> = arguments
            .iter()
            .map(|word| word.to_string_lossy())
            .collect();
        let words = words.join(" ");
        let (left, switches) = FrameLayerSwitches::taken_from_arguments(arguments)?;
        if left.is_empty() {
            Ok(Self { switches, words })
        } else {
            Err(format!(
                "it takes only the switches {}, not {words}",
                FrameLayerSwitches::USAGE
            ))
        }
    }

    /// The scene watcher whose posts name the switches: of the pass over the scenarios of frame layers when
    /// `NOTEBOOK_MEASURING_LAYER_SCENARIOS` is set, or else of the app's own pass.
    #[must_use]
    pub fn scene_watcher(&self, options: MeasuringOptions) -> Box<dyn SceneWatcher> {
        let options = MeasuringOptions {
            layer_switches: self.words.clone(),
            ..options
        };
        if std::env::var_os(LAYER_SCENARIOS_VARIABLE).is_none() {
            return measuring_scene_watcher(options);
        }
        let layers_off = self.switches.layers_off;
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
    pub fn run(&self, app: NotebookApp, options: IosOptions) -> NotIos {
        run_measuring_layers(
            app.with_layers_off(self.switches.layers_off),
            options,
            FrameLayerDrawing::of_switches(
                self.switches.straight_through,
                self.switches.band_length,
            ),
        )
    }
}
