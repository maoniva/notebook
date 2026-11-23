use std::path::{Path, PathBuf};

use geometry::Point;
use host_contract::{
    EventOutcome, HostRequest, KeyEvent, KeyState, Modifiers, PointerKind, PointerShape,
    ScrollDelta, ScrollEvent, ScrollPhase, Scrolling,
};
use notebook_editor::ActionRow;
use notebook_model::{NoteId, Time};
use notebook_store::{Save, ViewportAnchorToSave};

use crate::generated_library::{make_library_file, write_library_file};
use crate::scratch_folder::ScratchFolder;
use crate::script::clipboard_steps::ScriptClipboard;
use crate::script::drawn_frames::DrawnFrames;
use crate::script::haptic_steps::ScriptHaptics;
use crate::script::key_steps::press_key;
use crate::script::library_names::LibraryNames;
use crate::script::recorded_storage::RecordedStorage;
use crate::script::scene::{HostKind, Scene, SceneLibrary};
use crate::script::script_host::ScriptHost;
use crate::script::steps::{Expectation, InputStep, POINTER_SHAPES, SavedAnchor, Step};
use crate::script::stored_image::compare_with_stored_image;
use crate::script::written_library::written_library;
use crate::script::{Failure, OpenScriptHost};
use launching::{AppSettings, launched_app};

mod block_checks;
mod clipboard_checks;
mod control_checks;
pub(in crate::script) mod described_checks;
mod drawn_checks;
mod input_method_checks;
mod launching;
mod list_drag_checks;
mod loading_checks;
mod menu_bar_checks;
mod pointer_steps;
mod saving_checks;
mod scroller_checks;
mod selection_checks;
mod sidebar_checks;
mod toolbar_checks;
mod touch_checks;
mod window_checks;

const LIBRARIES_AREA: &str = "scripts";

const MOST_REPEATS: u32 = 100_000;

const PAGE_OF_CONTROLS: &str = "a page of controls runs against the kit's test app";

/// A script being run: the app on a script host, and what the steps so far saw of it.
pub struct ScriptRun {
    host: Box<dyn ScriptHost>,
    stored_images: PathBuf,
    last_refresh_drew: Option<bool>,
    last_outcome: Option<EventOutcome>,
    requests: Vec<HostRequest>,
    drawn_frames: DrawnFrames,
    names: LibraryNames,
    library_folder: ScratchFolder,
    library_path: PathBuf,
    launched_at: Time,
    app_settings: AppSettings,
    pointer_shape: Option<PointerShape>,
    storage: RecordedStorage,
    haptics: ScriptHaptics,
    clipboard: ScriptClipboard,
    text_input_requests: Vec<String>,
    window_growths: Vec<(f32, f32)>,
    fingers_at: Option<Point>,
    menu_bar: Vec<host_contract::MenuBarMenu>,
}

impl ScriptRun {
    /// Makes the scene's library in a new folder and starts the app on it in the host `open_host` opens for `host`,
    /// failing on the scene's first step if the library or the host cannot be made; `None` when not run there.
    pub fn start(
        scene: &Scene,
        host: HostKind,
        stored_images: &Path,
        open_host: &mut OpenScriptHost<'_>,
    ) -> Result<Option<Self>, Failure> {
        let line = scene.first_step_line;
        let failure = |message: String| Failure { line, message };
        let save = match &scene.library {
            SceneLibrary::Generated(recipe) => recipe.content(),
            SceneLibrary::Written(notes) => written_library(notes)?,
            SceneLibrary::Empty => Save::default(),
            SceneLibrary::Controls(_) => return Err(failure(PAGE_OF_CONTROLS.to_owned())),
        };
        let library_folder = ScratchFolder::new(LIBRARIES_AREA)
            .map_err(|error| failure(format!("the library's folder cannot be made: {error}")))?;
        let path = library_folder.path().join("library.sqlite");
        let names = LibraryNames::of(&save);
        make_library_file(save, &path)
            .map_err(|error| failure(format!("the library cannot be made: {error}")))?;
        let storage = RecordedStorage::default();
        let app_settings = AppSettings {
            default_text_size: scene.default_text_size,
            blocks_laid_out_in_a_frame: scene.blocks_laid_out_in_a_frame,
            sidebars_at_first_launch: scene.sidebars_at_first_launch,
        };
        let app =
            launched_app(&path, scene.launched_at, app_settings, &storage).map_err(failure)?;
        let Some(host) = open_host(
            app,
            host.state_at(scene.app_area, scene.scale),
            host.words(),
            scene.test_host_step.as_deref(),
        )
        .map_err(failure)?
        else {
            return Ok(None);
        };
        let mut run = Self {
            host,
            stored_images: stored_images.to_path_buf(),
            last_refresh_drew: None,
            last_outcome: None,
            requests: Vec::new(),
            drawn_frames: DrawnFrames::default(),
            names,
            library_folder,
            library_path: path,
            launched_at: scene.launched_at,
            app_settings,
            pointer_shape: None,
            storage,
            haptics: ScriptHaptics::default(),
            clipboard: ScriptClipboard::default(),
            text_input_requests: Vec::new(),
            window_growths: Vec::new(),
            fingers_at: None,
            menu_bar: Vec::new(),
        };
        run.take_requests();
        Ok(Some(run))
    }

    /// Takes one step, the words `text` on `line`, saying what differed if it is not met.
    pub fn take(&mut self, line: usize, text: &str, step: &Step) -> Result<(), String> {
        self.host.step_starting(line, text);
        self.take_one(step)
    }

    fn take_one(&mut self, step: &Step) -> Result<(), String> {
        let taken = match step {
            Step::Input(input) => self.take_input(input),
            Step::Expect(expectation) => self.check(expectation),
            Step::Toolbar(toolbar_step) => self.take_toolbar_step(toolbar_step),
            Step::Touch(touch_step) => self.take_touch_step(touch_step),
            Step::Clipboard(clipboard) if clipboard.is_input() => {
                self.take_clipboard_input(clipboard)
            }
            Step::Clipboard(clipboard) => self.check_clipboard(clipboard),
            Step::Scroller(scroller_step) => self.take_scroller_step(scroller_step),
            Step::Sidebar(sidebar_step) => self.take_sidebar_step(sidebar_step),
            Step::MenuBar(menu_bar_step) => self.take_menu_bar_step(menu_bar_step),
            Step::Described(described_step) => self.take_described_step(described_step),
            Step::RepeatUntilNoFrame(steps) => return self.repeat_until_no_frame(steps),
        };
        self.take_requests();
        let app = self.host.app();
        let notes: Vec<NoteId> = app.notes().iter().map(|summary| summary.id).collect();
        self.names.follow(&notes, app.loaded_run());
        taken.and_then(|()| self.check_every_control_labelled())
    }

    fn repeat_until_no_frame(&mut self, steps: &[Step]) -> Result<(), String> {
        for round in 1..=MOST_REPEATS {
            for step in steps {
                self.take_one(step)
                    .map_err(|message| format!("in round {round}, {message}"))?;
                if *step == Step::Input(InputStep::Refresh) && self.last_refresh_drew == Some(false)
                {
                    return Ok(());
                }
            }
        }
        Err(format!(
            "expected a refresh to draw no frame within {MOST_REPEATS} rounds, but each drew one"
        ))
    }

    fn note_frame_drawn(&mut self) {
        self.drawn_frames.note(self.host.app());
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
        if let Some(menus) = requests.iter().rev().find_map(|request| match request {
            HostRequest::SetMenuBar(menus) => Some(menus),
            _ => None,
        }) {
            self.menu_bar.clone_from(menus);
        }
        self.window_growths
            .extend(requests.iter().filter_map(|request| match request {
                HostRequest::GrowWindow { left, right, .. } => Some((*left, *right)),
                _ => None,
            }));
        self.requests.extend(requests);
    }

    fn take_input(&mut self, step: &InputStep) -> Result<(), String> {
        let outcome = match *step {
            InputStep::Refresh => {
                return self.host.refresh().map(|drew| {
                    self.last_refresh_drew = Some(drew);
                    if drew {
                        self.note_frame_drawn();
                    }
                });
            }
            InputStep::ForceFrame => {
                return self.host.force_frame().map(|()| self.note_frame_drawn());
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
            InputStep::WindowFocus(focused) => Ok(self.host.set_window_focus(focused)),
            InputStep::Appearance(appearance) => self.host.change_appearance(appearance),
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
            InputStep::Storage(storage_step) => {
                self.take_storage_step(storage_step);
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

    fn launch_again(&mut self, anchor: Option<SavedAnchor>) -> Result<(), String> {
        if let Some(anchor) = anchor {
            let notebook = self
                .names
                .notebook()
                .ok_or("the library has no notebook to save a viewport anchor for")?;
            let save = Save {
                viewport_anchor: Some(ViewportAnchorToSave {
                    notebook,
                    block: self.names.block(anchor.block)?,
                    distance_below_viewport_top: anchor.distance_below_viewport_top,
                    height_above_in_note: None,
                }),
                ..Save::default()
            };
            write_library_file(save, &self.library_path)
                .map_err(|error| format!("the viewport anchor cannot be saved: {error}"))?;
        }
        let app = launched_app(
            &self.library_path,
            self.launched_at,
            self.app_settings,
            &self.storage,
        )?;
        self.requests.clear();
        self.last_refresh_drew = None;
        self.last_outcome = None;
        self.pointer_shape = None;
        self.clipboard.forget_requests();
        self.host.launch_again(app)
    }

    fn scroll(
        &mut self,
        delta: ScrollDelta,
        phase: ScrollPhase,
        at: Option<Point>,
    ) -> Result<EventOutcome, String> {
        let state = self.host.state();
        let middle = Point::new(state.area.size.width / 2.0, state.area.size.height / 2.0);
        let scroll = ScrollEvent {
            delta,
            phase,
            position: at.unwrap_or(middle),
            modifiers: Modifiers::NONE,
        };
        if state.abilities.scrolling == Scrolling::HostScroller {
            if phase != ScrollPhase::Wheel && state.abilities.primary_pointer == PointerKind::Finger
            {
                return Err(
                    "a host whose pointer is a finger has no trackpad; pan a finger instead"
                        .to_owned(),
                );
            }
            return self.host.turn_platform_wheel(scroll);
        }
        Ok(self.host.send_scroll(scroll))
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
            Expectation::OverSelectionLike(name) => self.check_over_selection_like(name),
            Expectation::Bounce(expected) => self.check_bounce(*expected),
            Expectation::NoDrift => self.drawn_frames.check_no_drift(),
            Expectation::Caret(position) => self.check_caret(*position),
            Expectation::BlocksLoaded(first, last) => self.check_blocks_loaded(*first, *last),
            Expectation::Selection { anchor, head } => self.check_selection(*anchor, *head),
            Expectation::CaretDrawn(expected) => self.check_caret_drawn(*expected),
            Expectation::OnlyBlocksLoaded(from, to) => self.check_only_blocks_loaded(*from, *to),
            Expectation::PointerShape(expected) => self.check_pointer_shape(*expected),
            Expectation::NoteBlocks { note, blocks } => self.check_note_blocks(*note, blocks),
            Expectation::NoteBlockIds { note, ids } => self.check_note_block_ids(*note, ids),
            Expectation::ComposingRange(expected) => self.check_composing_range(*expected),
            Expectation::InputText(expected) => self.check_input_text(expected),
            Expectation::CaretRectAnswered { offset, rect } => {
                self.check_caret_rect_answered(*offset, *rect)
            }
            Expectation::SelectionRectsAnswered(expected) => {
                self.check_selection_rects_answered(expected)
            }
            Expectation::FillsDrawn(fill, expected) => self.check_fills_drawn(*fill, expected),
            Expectation::NoteCount(count) => self.check_note_count(*count),
            Expectation::Control(name, rect) => self.check_control(name, *rect),
            Expectation::ControlInk(name, ink) => self.check_control_ink(name, *ink),
            Expectation::NotebookHeight(expected) => self.check_notebook_height(*expected),
            Expectation::Haptics(expected) => self.haptics.check(expected, self.host.state()),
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

    fn check_frame_like(&self, name: &str) -> Result<(), String> {
        let image = self
            .host
            .last_frame_image()
            .map_err(|why| format!("expected a frame like {name}, but {why}"))?
            .ok_or_else(|| format!("expected a frame like {name}, but no frame has been drawn"))?;
        compare_with_stored_image(
            image,
            &self.stored_images,
            name,
            self.host.frame_channel_tolerance(),
        )
    }
}

impl ScriptRun {
    fn check_caret_drawn(&self, expected: Option<Point>) -> Result<(), String> {
        let said = |place: Option<Point>| {
            place.map_or_else(
                || "no caret".to_owned(),
                |place| format!("the caret at {} {}", place.x, place.y),
            )
        };
        if !self.host.has_drawn_frame() {
            return Err(format!(
                "expected {} drawn, but no frame has been drawn",
                said(expected)
            ));
        }
        let drawn = self.host.app().drawn_caret().map(|rect| rect.origin);
        if drawn == expected {
            return Ok(());
        }
        Err(format!(
            "expected {} drawn, but the last frame drew {}",
            said(expected),
            said(drawn)
        ))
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
