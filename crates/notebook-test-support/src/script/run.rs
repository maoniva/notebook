use std::path::{Path, PathBuf};

use drawing_skia::Image;
use geometry::Point;
use host_contract::{
    EventOutcome, HostRequest, KeyEvent, KeyState, PointerShape, ScrollDelta, ScrollPhase,
};
use notebook_editor::ActionRow;
use notebook_store::Save;
use stored_images::StoredImages;

use crate::scratch_folder::ScratchFolder;
use crate::script::clipboard_steps::ScriptClipboard;
use crate::script::controls_run::set_value_checks;
use crate::script::drawn_fills::check_no_fill_drawn;
use crate::script::drawn_frames::DrawnFrames;
use crate::script::drawn_in_steps::check_drawn_in;
use crate::script::frame_checks::{compare_with_stored_image, no_frame_to_compare};
use crate::script::haptic_steps::ScriptHaptics;
use crate::script::key_steps::press_key;
use crate::script::library_names::LibraryNames;
use crate::script::recorded_storage::RecordedStorage;
use crate::script::scene::{HostKind, Scene, SceneLibrary};
use crate::script::script_host::ScriptHost;
use crate::script::scripted_sync::ScriptedSync;
use crate::script::steps::{Expectation, InputStep, POINTER_SHAPES, Step};
use crate::script::written_library::written_library;
use crate::script::{Failure, OpenScriptHost};
pub use instruction_counting::CountingStart;
pub(in crate::script) use instruction_counting::counted_step;
use launching::{AppSettings, LaunchedSync, launched_app};
pub use launching::{DeviceSync, RunPlace};
use setting_checks::store_setting_lines;
pub use sync_checks::DeviceStart;
use sync_checks::prepared_library;

mod block_checks;
mod clipboard_checks;
mod control_checks;
pub(in crate::script) mod described_checks;
mod drawn_checks;
mod expectation_steps;
mod frame_record_checks;
mod input_method_checks;
mod instruction_counting;
mod launching;
mod library_file;
mod list_drag_checks;
mod loading_checks;
mod menu_bar_checks;
mod pointer_steps;
pub(in crate::script) mod repeating;
mod saving_checks;
mod scroller_checks;
mod selection_checks;
mod setting_checks;
mod sidebar_checks;
mod sync_checks;
mod taking;
mod toolbar_checks;
mod touch_checks;
mod window_checks;

const LIBRARIES_AREA: &str = "scripts";

const PAGE_OF_CONTROLS: &str = "a page of controls runs against the kit's test app";

/// A script being run: the app on a script host, and what the steps so far saw of it.
pub struct ScriptRun {
    host: Box<dyn ScriptHost>,
    stored_images: StoredImages,
    last_refresh_drew: Option<bool>,
    last_outcome: Option<EventOutcome>,
    requests: Vec<HostRequest>,
    drawn_frames: DrawnFrames,
    names: LibraryNames,
    library_folder: ScratchFolder,
    library_path: PathBuf,
    app_settings: AppSettings,
    pointer_shape: Option<PointerShape>,
    storage: RecordedStorage,
    haptics: ScriptHaptics,
    clipboard: ScriptClipboard,
    text_input_requests: Vec<String>,
    window_growths: Vec<(f32, f32)>,
    window_chrome_opacities: Vec<f32>,
    fingers_at: Option<Point>,
    sync: Option<DeviceSync>,
    scripted_sync: Option<ScriptedSync>,
    menu_bar: Vec<host_contract::MenuBarMenu>,
    menu_bar_asked_for: bool,
    counting_instructions: bool,
    frame_drawn_unnoted: bool,
}

impl ScriptRun {
    /// Makes the scene's library in a new folder and starts the app on it in the host `open_host` opens for `host`,
    /// failing on the scene's first step if the library or the host cannot be made; `None` when not run there.
    pub fn start(
        scene: &Scene,
        host: HostKind,
        stored_images: &StoredImages,
        open_host: &mut OpenScriptHost<'_>,
    ) -> Result<Option<Self>, Failure> {
        let place = RunPlace {
            host,
            stored_images,
        };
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
        let RunPlace {
            host,
            stored_images,
        } = place;
        set_value_checks(scene.counting_start.check_switch());
        let line = scene.first_step_line;
        let failure = |message: String| Failure { line, message };
        let save = scene_library_content(scene)?;
        let library_folder = ScratchFolder::new(LIBRARIES_AREA)
            .map_err(|error| failure(format!("the library's folder cannot be made: {error}")))?;
        let path = library_folder.path().join("library.sqlite");
        let names = LibraryNames::of(&save);
        let mut sync = made_library(scene, save, &path, host, device)?;
        let storage = RecordedStorage::default();
        let app_settings = AppSettings::of(scene);
        let mut scripted_sync = None;
        let launched_sync = LaunchedSync::chosen(
            sync.as_mut(),
            scene.sync_engine_scripted,
            &mut scripted_sync,
        );
        let opened = scene.counting_start.launch(|| {
            let app = launched_app(&path, app_settings, &storage, launched_sync)?;
            let state = scene.host_state(host);
            open_host(app, state, host.words(), scene.test_host_step.as_deref())
        });
        let Some(host) = opened.map_err(failure)? else {
            return Ok(None);
        };
        let mut run = Self {
            host,
            stored_images: stored_images.clone(),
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
            text_input_requests: Vec::new(),
            window_growths: Vec::new(),
            window_chrome_opacities: Vec::new(),
            fingers_at: None,
            sync,
            scripted_sync,
            menu_bar: Vec::new(),
            menu_bar_asked_for: false,
            counting_instructions: scene.counting_start == CountingStart::Launch,
            frame_drawn_unnoted: false,
        };
        run.hand_over_key_store().map_err(failure)?;
        run.take_requests();
        Ok(Some(run))
    }

    /// Takes one step, the words `text` on `line`, saying what differed if it is not met.
    pub fn take(&mut self, line: usize, text: &str, step: &Step) -> Result<(), String> {
        self.host.step_starting(line, text);
        self.take_one(step)
    }

    fn note_frame_if_drawn(&mut self) -> Result<(), String> {
        if std::mem::take(&mut self.frame_drawn_unnoted) {
            self.note_frame_drawn()
        } else {
            Ok(())
        }
    }

    fn note_frame_drawn(&mut self) -> Result<(), String> {
        self.drawn_frames
            .note(self.host.last_frame(), self.host.app());
        self.check_records_against_frame()
    }

    fn take_requests(&mut self) {
        let requests = self.host.take_requests();
        for request in &requests {
            if let HostRequest::PointerShape(shape) = request {
                self.pointer_shape = Some(*shape);
            }
        }
        self.haptics.take_requests(&requests);
        self.clipboard.take_requests(&requests);
        self.note_text_input_requests(&requests);
        for request in &requests {
            if let HostRequest::SetMenuBar(menus) = request {
                self.menu_bar.clone_from(menus);
                self.menu_bar_asked_for = true;
            }
        }
        self.window_growths
            .extend(requests.iter().filter_map(|request| match request {
                HostRequest::GrowWindow { left, right, .. } => Some((*left, *right)),
                _ => None,
            }));
        self.window_chrome_opacities
            .extend(requests.iter().filter_map(|request| match request {
                HostRequest::SetWindowChromeOpacity(opacity) => Some(*opacity),
                _ => None,
            }));
        self.requests.extend(requests);
    }

    fn take_input(&mut self, step: &InputStep) -> Result<(), String> {
        let outcome = match *step {
            InputStep::Refresh => {
                let drew = self.host.refresh()?;
                self.last_refresh_drew = Some(drew);
                self.frame_drawn_unnoted = drew;
                return Ok(());
            }
            InputStep::ForceFrame => {
                self.host.force_frame()?;
                self.frame_drawn_unnoted = true;
                return Ok(());
            }
            InputStep::Wait(duration) => {
                self.host.advance_time(duration);
                self.haptics.wait(duration);
                return Ok(());
            }
            InputStep::Scroll { delta, at } => {
                self.fingers_at = None;
                self.scroll(delta, ScrollPhase::Wheel, at)
            }
            InputStep::Fingers { phase, pixels, at } => {
                if phase == ScrollPhase::FingerStart {
                    self.fingers_at = at;
                }
                self.scroll(ScrollDelta::Pixels(pixels), phase, self.fingers_at)
            }
            InputStep::AppArea(size) => self.host.resize_app_area(size),
            InputStep::Pointer(pointer_step, place) => self.use_mouse(pointer_step, place),
            InputStep::MouseLeaveOrCancel(step, at) => self.leave_or_cancel_mouse(step, at),
            InputStep::WindowFocus(focused) => Ok(self.host.set_window_focus(focused)),
            InputStep::Appearance(appearance) => self.host.change_appearance(appearance),
            InputStep::TimeZone(ref time_zone) => self.host.change_time_zone(time_zone),
            InputStep::LaunchAgain(anchor) => return self.launch_again(anchor),
            InputStep::PressKeysFor(row) => self.press_keys_for(row),
            InputStep::PressKey(ref key) => Ok(press_key(self.host.as_mut(), key)),
            InputStep::Type(ref text) => Ok(self.type_text(text)),
            InputStep::InputMethodCommits(ref text) => Ok(self.host.commit_text(text)),
            InputStep::PlaceWindow(place) => self.host.place_window(place),
            InputStep::InputMethod(ref input) => self.host.use_input_method(input),
            InputStep::Lifecycle(lifecycle) => {
                self.host.send_lifecycle(lifecycle);
                return Ok(());
            }
            InputStep::Storage(ref storage_step) => return self.take_storage_step(storage_step),
            InputStep::CountInstructionsFromHere => {
                self.counting_instructions = true;
                return Ok(());
            }
        };
        outcome.map(|outcome| self.last_outcome = Some(outcome))
    }

    fn press_keys_for(&mut self, row: &ActionRow) -> Result<EventOutcome, String> {
        let conventions = self.host.state().abilities.key_conventions;
        let chord = row.keys(conventions).first().ok_or_else(|| {
            format!(
                "the action \"{}\" has no keys under {conventions:?}",
                row.name
            )
        })?;
        let pressed = chord.pressed();
        let released = KeyEvent {
            state: KeyState::Released,
            ..pressed.clone()
        };
        let outcome = self.host.send_key(pressed);
        self.host.send_key(released);
        Ok(outcome)
    }

    /// Whether the app handled the last input it was sent.
    pub fn handled_last_input(&self) -> bool {
        self.last_outcome == Some(EventOutcome::Handled)
    }

    /// Ends the run of a script that failed, leaving its library on disk, and gives the library file's path.
    pub fn keep_library(self) -> PathBuf {
        self.library_folder.keep().join("library.sqlite")
    }

    /// Ends the run once every step has passed.
    pub fn finish(&mut self) -> Result<(), String> {
        self.host.finish()
    }

    fn check(&mut self, step: &Expectation) -> Result<(), String> {
        match step {
            Expectation::Frame => self.check_refresh(true),
            Expectation::NoFrame => self.check_refresh(false),
            Expectation::Outcome(expected) => self.check_outcome(*expected),
            Expectation::ViewportOffset(expected) => self.check_viewport_offset(*expected),
            Expectation::BlockTops(expected) => self.check_block_tops(expected),
            Expectation::BlocksDrawn => self.check_blocks_drawn(),
            Expectation::PaperInPlaceOfBlocks(pixels) => self.check_paper_drawn(*pixels),
            Expectation::ListDrag(expectation) => self.check_list_drag(expectation),
            Expectation::TextSize(expected) => self.check_text_size(*expected),
            Expectation::ListNumbers(expected) => self.check_list_numbers(expected),
            Expectation::FrameLike(name) => self.check_frame_like(name),
            Expectation::SameFrameDrawnAgain => self.check_same_frame_drawn_again(),
            Expectation::OverSelectionLike(name) => self.check_over_selection_like(name),
            Expectation::Slots(_) | Expectation::Surfaces(_) => self.check_slots_laid(step),
            Expectation::Bounce(expected) => self.check_bounce(*expected),
            Expectation::NoDrift => self.drawn_frames.check_no_drift(),
            Expectation::Caret(position) => self.check_caret(*position),
            Expectation::BlocksLoaded(first, last) => self.check_blocks_loaded(*first, *last),
            Expectation::Selection { anchor, head } => self.check_selection(*anchor, *head),
            Expectation::CaretDrawn(expected) => self.check_caret_drawn(*expected),
            Expectation::OnlyBlocksLoaded(from, to) => self.check_only_blocks_loaded(*from, *to),
            Expectation::NoBlockLoadedTwice => self.check_no_block_loaded_twice(),
            Expectation::PointerShape(expected) => self.check_pointer_shape(*expected),
            Expectation::NoteBlocks { note, blocks } => self.check_note_blocks(*note, blocks),
            Expectation::NoteBlockIds { note, ids } => self.check_note_block_ids(*note, ids),
            Expectation::ComposingRange(expected) => self.check_composing_range(*expected),
            Expectation::InputText(expected) => self.check_input_text(expected),
            Expectation::CaretRectAnswered { offset, rect } => {
                self.check_caret_rect_answered(*offset, *rect)
            }
            Expectation::SelectionRectsAnswered(rects) => {
                self.check_selection_rects_answered(rects)
            }
            Expectation::FillsDrawn(fill, expected) => self.check_fills_drawn(*fill, expected),
            Expectation::NoFillDrawn(fill) => check_no_fill_drawn(
                self.host.last_frame(),
                self.host.state().preferences.appearance,
                *fill,
            ),
            Expectation::DrawnIn(expected) => check_drawn_in(
                self.host.last_frame(),
                self.host.state().preferences.appearance,
                expected,
            ),
            Expectation::NoteCount(count) => self.check_note_count(*count),
            Expectation::Control(name, rect) => self.check_control(name, *rect),
            Expectation::ControlInk(name, ink) => self.check_control_ink(name, *ink),
            Expectation::DevicePixels { x, y, colours } => {
                self.check_device_pixels(*x, *y, colours)
            }
            Expectation::NotebookHeight(expected) => self.check_notebook_height(*expected),
            Expectation::Haptics(expected) => self.haptics.check(expected, self.host.state()),
            Expectation::DrawnAgain(expected) => self.check_drawn_again(expected),
            Expectation::LayerGroupsCovering(expected) => self.check_layer_groups(expected),
            Expectation::ActionsApplied(expected) => self.check_actions_applied(expected),
            Expectation::Setting(setting) => self.check_setting(setting),
            Expectation::Saving(saving) => self.check_saving(saving),
            Expectation::NoteBlockCount(note, count) => self.check_note_block_count(*note, *count),
            Expectation::Window(window) => self.check_window(window),
        }
    }

    fn check_refresh(&self, expected_frame: bool) -> Result<(), String> {
        let expected = if expected_frame {
            "a frame"
        } else {
            "no frame"
        };
        match self.last_refresh_drew {
            None => Err(format!(
                "expected {expected}, but the script has not refreshed"
            )),
            Some(drew) if drew == expected_frame => Ok(()),
            Some(true) => Err(format!("expected {expected}, but the app asked for one")),
            Some(false) => Err(format!("expected {expected}, but the app asked for none")),
        }
    }

    fn check_outcome(&self, expected: EventOutcome) -> Result<(), String> {
        let said = |outcome| match outcome {
            EventOutcome::Handled => "handled",
            EventOutcome::Ignored => "ignored",
        };
        match self.last_outcome {
            None => Err(format!(
                "expected {}, but no input has been sent",
                said(expected)
            )),
            Some(outcome) if outcome == expected => Ok(()),
            Some(outcome) => Err(format!(
                "expected the last input {}, but the app {} it",
                said(expected),
                said(outcome)
            )),
        }
    }

    fn check_viewport_offset(&self, expected: u64) -> Result<(), String> {
        match self.host.app().viewport_offset() {
            None => Err(format!(
                "expected the viewport offset {expected}, but the notebook view is not open"
            )),
            Some(offset) if offset == expected => Ok(()),
            Some(offset) => Err(format!(
                "expected the viewport offset {expected}, but it is {offset}"
            )),
        }
    }

    fn check_frame_like(&mut self, name: &str) -> Result<(), String> {
        if !self.host.has_drawn_frame() {
            return Err(no_frame_to_compare(name));
        }
        if self.host.skip_stored_image(name) {
            return Ok(());
        }
        let image = self
            .host
            .last_frame_image()
            .map_err(|why| format!("expected a frame like {name}, but {why}"))?
            .ok_or_else(|| no_frame_to_compare(name))?;
        self.compare_with_stored_image(name, image)
    }
}

impl ScriptRun {
    fn compare_with_stored_image(&self, name: &str, image: Image) -> Result<(), String> {
        compare_with_stored_image(
            &self.stored_images,
            name,
            image,
            self.host.frames_drawn_on(),
        )
    }

    fn check_pointer_shape(&self, expected: PointerShape) -> Result<(), String> {
        let said = |shape: PointerShape| {
            POINTER_SHAPES
                .iter()
                .find(|(_, named)| *named == shape)
                .map_or("an unnamed shape", |(words, _)| words)
        };
        match self.pointer_shape {
            Some(shape) if shape == expected => Ok(()),
            Some(shape) => Err(format!(
                "expected the pointer shape {}, but the app last asked for {}",
                said(expected),
                said(shape)
            )),
            None => Err(format!(
                "expected the pointer shape {}, but the app has asked for none",
                said(expected)
            )),
        }
    }
}

pub(super) fn joined(values: impl Iterator<Item = impl ToString>) -> String {
    values
        .map(|value| value.to_string())
        .collect::<Vec<_>>()
        .join(" ")
}

/// Makes the scene's library file at `path` for the one device, or for `device` of several, and stores the values its
/// `setting` lines give it.
fn made_library(
    scene: &Scene,
    save: Save,
    path: &Path,
    host: HostKind,
    device: Option<DeviceStart<'_>>,
) -> Result<Option<DeviceSync>, Failure> {
    let device_name = device.as_ref().map(|device| device.name);
    let file_to_copy = scene.library.file_to_copy();
    let sync =
        prepared_library(save, file_to_copy.as_deref(), path, device).map_err(|message| {
            Failure {
                line: scene.first_step_line,
                message,
            }
        })?;
    store_setting_lines(scene, device_name, host, path)?;
    Ok(sync)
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
