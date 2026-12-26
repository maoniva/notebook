use drawing_skia::LayerGroupDrawing;
use notebook_store::Save;
use stored_images::StoredImages;

use super::launching::{AppSettings, LaunchedSync, launched_app};
use super::sync_checks::made_library;
use super::{CountingStart, DeviceStart, RunPlace, ScriptRun};
use crate::layer_checks::LayerChecks;
use crate::scratch_folder::ScratchFolder;
use crate::script::clipboard_steps::ScriptClipboard;
use crate::script::controls_run::set_value_checks;
use crate::script::drawn_frames::DrawnFrames;
use crate::script::haptic_steps::ScriptHaptics;
use crate::script::library_names::LibraryNames;
use crate::script::recorded_storage::RecordedStorage;
use crate::script::scene::{HostKind, Scene, SceneLibrary};
use crate::script::spelling_steps::ScriptSpellChecker;
use crate::script::text_input_checks::ScriptTextInputRequests;
use crate::script::written_library::written_library;
use crate::script::{Failure, OpenScriptHost, ScriptHost};

const LIBRARIES_AREA: &str = "scripts";

const PAGE_OF_CONTROLS: &str = "a page of controls runs against the kit's test app";

impl ScriptRun {
    /// Makes the scene's library in a new folder and starts the app on it in the host `open_host` opens for `host`,
    /// failing on the scene's first step if the library or the host cannot be made; `None` when not run there.
    pub fn start(
        scene: &Scene,
        host: HostKind,
        stored_images: &StoredImages,
        open_host: &mut OpenScriptHost<'_>,
    ) -> Result<Option<Self>, Failure> {
        let place = RunPlace::of_a_script(host, stored_images);
        Self::start_device(scene, place, open_host, None)
    }

    /// Starts a run as [`Self::start`] does, as one of several devices when `device` says which: the device that
    /// holds the library first pushes the scene's library before its app launches, and the others pull it into a
    /// new file.
    pub fn start_device(
        scene: &Scene,
        place: RunPlace<'_>,
        open_host: &mut OpenScriptHost<'_>,
        device: Option<DeviceStart<'_>>,
    ) -> Result<Option<Self>, Failure> {
        set_value_checks(scene.counting_start.check_switch());
        let line = scene.first_step_line;
        let failure = |message: String| Failure { line, message };
        let save = scene_library_content(scene)?;
        let library_folder = ScratchFolder::new(LIBRARIES_AREA)
            .map_err(|error| failure(format!("the library's folder cannot be made: {error}")))?;
        let path = library_folder.path().join("library.sqlite");
        let names = LibraryNames::of(&save);
        let mut sync = made_library(scene, save, &path, place.host, device)?;
        let storage = RecordedStorage::default();
        let app_settings = AppSettings::beside(&path, scene).map_err(failure)?;
        let mut scripted_sync = None;
        let launched_sync = LaunchedSync::chosen(
            sync.as_mut(),
            scene.sync_engine_scripted,
            &mut scripted_sync,
        );
        let opened = scene.counting_start.launch(|| {
            let app = launched_app(&path, app_settings, &storage, launched_sync)?;
            let state = scene.host_state(place.host);
            let words = place.host.words();
            open_host(app, state, &words, scene.test_host_line.as_deref())
        });
        let Some(mut host) = opened.map_err(failure)? else {
            return Ok(None);
        };
        draw_as_the_scene_says(scene, host.as_mut()).map_err(failure)?;
        let mut run = Self {
            layer_checks: layer_checks_for(scene, place, host.as_ref()),
            host,
            stored_images: place.stored_images.clone(),
            last_refresh_drew: None,
            last_outcome: None,
            requests: Vec::new(),
            drawn_frames: DrawnFrames::default(),
            names,
            library_folder,
            library_path: path,
            app_settings,
            pointer_shape: None,
            storage,
            haptics: ScriptHaptics::default(),
            clipboard: ScriptClipboard::default(),
            spell_checker: ScriptSpellChecker::default(),
            text_input_requests: ScriptTextInputRequests::default(),
            window_growths: Vec::new(),
            window_chrome_opacities: Vec::new(),
            fingers_at: None,
            sync,
            scripted_sync,
            menu_bar: host_contract::MenuBar::default(),
            appearance_asked: None,
            menu_bar_asked_for: false,
            counting_instructions: scene.counting_start == CountingStart::Launch,
            frame_drawn_unnoted: false,
        };
        run.hand_over_key_store().map_err(failure)?;
        run.take_requests();
        Ok(Some(run))
    }
}

fn draw_as_the_scene_says(scene: &Scene, host: &mut dyn ScriptHost) -> Result<(), String> {
    match scene.layer_group_drawing {
        LayerGroupDrawing::StraightThrough => Ok(()),
        LayerGroupDrawing::FromKeptImages => host.draw_from_kept_images(scene.memory_limit),
    }
}

fn layer_checks_for(
    scene: &Scene,
    place: RunPlace<'_>,
    host: &dyn ScriptHost,
) -> Option<LayerChecks> {
    let checks_layers = place.checks_layers && host.checks_layers();
    checks_layers.then(|| LayerChecks::within(scene.memory_limit))
}

fn scene_library_content(scene: &Scene) -> Result<Save, Failure> {
    Ok(match &scene.library {
        SceneLibrary::Generated(recipe) => recipe.content(),
        SceneLibrary::Written(notes) => written_library(notes)?,
        SceneLibrary::Empty | SceneLibrary::SavedFile(_) => Save::default(),
        SceneLibrary::Controls(_) => {
            return Err(Failure {
                line: scene.first_step_line,
                message: PAGE_OF_CONTROLS.to_owned(),
            });
        }
    })
}
