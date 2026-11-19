use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use geometry::{Point, Vector};
use host_contract::{
    EventOutcome, HostRequest, KeyEvent, KeyState, Modifiers, PointerShape, ScrollDelta,
    ScrollEvent, ScrollPhase, Scrolling,
};
use notebook_app::NotebookApp;
use notebook_editor::ActionRow;
use notebook_model::{NoteId, Time};
use notebook_store::{Save, ViewportAnchorToSave};
use notebook_store_sqlite::start_storage_thread;

use crate::generated_library::{make_library_file, write_library_file};
use crate::script::drawn_frames::DrawnFrames;
use crate::script::library_names::LibraryNames;
use crate::script::recorded_storage::RecordedStorage;
use crate::script::scene::{DefaultTextSize, HostKind, Scene, SceneLibrary};
use crate::script::script_host::ScriptHost;
use crate::script::steps::{POINTER_SHAPES, SavedAnchor, Step};
use crate::script::stored_image::compare_with_stored_image;
use crate::script::written_library::written_library;
use crate::script::{Failure, OpenScriptHost};

mod block_checks;
mod control_checks;
mod input_method_checks;
mod loading_checks;
mod pointer_steps;
mod saving_checks;
mod scroller_checks;
mod selection_checks;
mod window_checks;

const LIBRARIES_FOLDER: &str = "/var/tmp/notebook-rust/scripts";

const MOST_REPEATS: u32 = 100_000;

const RANDOM_SEED: u64 = 32;

static NEXT_LIBRARY: AtomicU32 = AtomicU32::new(0);

/// A script being run: the app on a script host, and what the steps so far saw of it.
pub struct ScriptRun {
    host: Box<dyn ScriptHost>,
    stored_images: PathBuf,
    last_refresh_drew: Option<bool>,
    last_outcome: Option<EventOutcome>,
    requests: Vec<HostRequest>,
    drawn_frames: DrawnFrames,
    names: LibraryNames,
    library_path: PathBuf,
    launched_at: Time,
    default_text_size: DefaultTextSize,
    pointer_shape: Option<PointerShape>,
    storage: RecordedStorage,
}

impl ScriptRun {
    /// Makes the scene's library in a new folder and starts the app on it in the host `open_host` opens for `host`,
    /// failing on the scene's first step if the library or the host cannot be made. Gives `None` when the script
    /// is not run under `host` here.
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
        };
        let folder = PathBuf::from(LIBRARIES_FOLDER).join(format!(
            "{}-{}",
            std::process::id(),
            NEXT_LIBRARY.fetch_add(1, Ordering::Relaxed)
        ));
        let path = folder.join("library.sqlite");
        let names = LibraryNames::of(&save);
        make_library_file(save, &path)
            .map_err(|error| failure(format!("the library cannot be made: {error}")))?;
        let storage = RecordedStorage::default();
        let app = launched_app(&path, scene.launched_at, scene.default_text_size, &storage)
            .map_err(failure)?;
        let Some(host) =
            open_host(app, host.state(scene.app_area), host.words()).map_err(failure)?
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
            library_path: path,
            launched_at: scene.launched_at,
            default_text_size: scene.default_text_size,
            pointer_shape: None,
            storage,
        };
        run.take_requests();
        Ok(Some(run))
    }

    /// Takes one step, the words `text` on `line`, saying what differed if it is not met.
    pub fn take(&mut self, line: usize, text: &str, step: &Step) -> Result<(), String> {
        self.host.step_starting(line, text);
        if let Step::RepeatUntilNoFrame(steps) = step {
            return self.repeat_until_no_frame(steps);
        }
        self.take_one(step)
    }

    fn take_one(&mut self, step: &Step) -> Result<(), String> {
        let taken = self.take_input(step).unwrap_or_else(|| self.check(step));
        self.take_requests();
        let app = self.host.app();
        let notes: Vec<NoteId> = app.notes().iter().map(|summary| summary.id).collect();
        self.names.follow(&notes, app.loaded_run());
        taken
    }

    fn repeat_until_no_frame(&mut self, steps: &[Step]) -> Result<(), String> {
        for round in 1..=MOST_REPEATS {
            for step in steps {
                self.take_one(step)
                    .map_err(|message| format!("in round {round}, {message}"))?;
                if *step == Step::Refresh && self.last_refresh_drew == Some(false) {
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
        self.requests.extend(requests);
    }

    fn take_input(&mut self, step: &Step) -> Option<Result<(), String>> {
        let outcome = match *step {
            Step::Refresh => {
                return Some(self.host.refresh().map(|drew| {
                    self.last_refresh_drew = Some(drew);
                    if drew {
                        self.note_frame_drawn();
                    }
                }));
            }
            Step::ForceFrame => {
                return Some(self.host.force_frame().map(|()| self.note_frame_drawn()));
            }
            Step::Wait(duration) => {
                self.host.advance_time(duration);
                return Some(Ok(()));
            }
            Step::Scroll(delta) => self.scroll(delta, ScrollPhase::Wheel),
            Step::Fingers { phase, pixels } => {
                self.scroll(ScrollDelta::Pixels(Vector::new(0.0, pixels)), phase)
            }
            Step::MoveScroller { offset, motion } => self.move_scroller(offset, motion),
            Step::MoveScrollerBy { distance, motion } => self.move_scroller_by(distance, motion),
            Step::AppArea(size) => self.host.resize_app_area(size),
            Step::Pointer(pointer_step, place) => self.use_mouse(pointer_step, place),
            Step::WindowFocus(focused) => Ok(self.host.set_window_focus(focused)),
            Step::LaunchAgain(anchor) => return Some(self.launch_again(anchor)),
            Step::PressKeysFor(row) => self.press_keys_for(row),
            Step::Type(ref text) => Ok(self.type_text(text)),
            Step::InputMethodCommits(ref text) => Ok(self.host.commit_text(text)),
            Step::PlaceWindow(place) => self.host.place_window(place),
            Step::InputMethod(ref input) => self.host.use_input_method(input),
            _ => return self.take_saving_input(step),
        };
        Some(outcome.map(|outcome| self.last_outcome = Some(outcome)))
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
            self.default_text_size,
            &self.storage,
        )?;
        self.requests.clear();
        self.last_refresh_drew = None;
        self.last_outcome = None;
        self.pointer_shape = None;
        self.host.launch_again(app)
    }

    fn scroll(&mut self, delta: ScrollDelta, phase: ScrollPhase) -> Result<EventOutcome, String> {
        let state = self.host.state();
        if state.abilities.scrolling == Scrolling::HostScroller {
            return Err(
                "a host that owns its scroller sends no scrolling input; move the scroller instead"
                    .to_owned(),
            );
        }
        let middle = Point::new(state.area.size.width / 2.0, state.area.size.height / 2.0);
        Ok(self.host.send_scroll(ScrollEvent {
            delta,
            phase,
            position: middle,
            modifiers: Modifiers::NONE,
        }))
    }

    /// Ends the run once every step has passed.
    pub fn finish(&mut self) -> Result<(), String> {
        self.host.finish()
    }

    fn check(&mut self, step: &Step) -> Result<(), String> {
        match step {
            Step::ExpectFrame => self.check_refresh(true),
            Step::ExpectNoFrame => self.check_refresh(false),
            Step::ExpectOutcome(expected) => self.check_outcome(*expected),
            Step::ExpectViewportOffset(expected) => self.check_viewport_offset(*expected),
            Step::ExpectBlockTops(expected) => self.check_block_tops(expected),
            Step::ExpectTextSize(expected) => self.check_text_size(*expected),
            Step::ExpectListNumbers(expected) => self.check_list_numbers(expected),
            Step::ExpectFrameLike(name) => self.check_frame_like(name),
            Step::ExpectScrollerMoves(expected) => self.check_scroller_moves(expected),
            Step::ExpectScrollerAt { offset, extent } => self.check_scroller_at(*offset, *extent),
            Step::ExpectBounce(expected) => self.check_bounce(*expected),
            Step::ExpectNoDrift => self.drawn_frames.check_no_drift(),
            Step::RepeatUntilNoFrame(_) => unreachable!("a repeat takes the steps it holds"),
            Step::ExpectCaret(position) => self.check_caret(*position),
            Step::ExpectBlocksLoaded(first, last) => self.check_blocks_loaded(*first, *last),
            Step::ExpectSelection { anchor, head } => self.check_selection(*anchor, *head),
            Step::ExpectCaretDrawn(expected) => self.check_caret_drawn(*expected),
            Step::ExpectOnlyBlocksLoaded(first, last) => {
                self.check_only_blocks_loaded(*first, *last)
            }
            Step::ExpectPointerShape(expected) => self.check_pointer_shape(*expected),
            Step::ExpectNoteBlocks { note, blocks } => self.check_note_blocks(*note, blocks),
            Step::ExpectNoteBlockIds { note, ids } => self.check_note_block_ids(*note, ids),
            Step::ExpectComposingRange(expected) => self.check_composing_range(*expected),
            Step::ExpectInputText(expected) => self.check_input_text(expected),
            Step::ExpectNoteCount(count) => self.check_note_count(*count),
            Step::ExpectControl(row, rect) => self.check_control(row, *rect),
            Step::ExpectNotebookHeight(expected) => self.check_notebook_height(*expected),
            Step::ExpectSaveAnswers(_)
            | Step::ExpectWindowCloses(_)
            | Step::ExpectNoteModified { .. }
            | Step::ExpectNoteCreated { .. }
            | Step::ExpectNotebookName(_)
            | Step::ExpectViewportAnchor(_) => self.check_saving(step),
            Step::ExpectWindowOpens(expected) => self.check_window_opens(*expected),
            Step::ExpectSavedWindowPlace(expected) => self.check_saved_window_place(*expected),
            Step::Refresh
            | Step::ForceFrame
            | Step::Scroll(_)
            | Step::Fingers { .. }
            | Step::MoveScroller { .. }
            | Step::MoveScrollerBy { .. }
            | Step::AppArea(_)
            | Step::Wait(_)
            | Step::Pointer(..)
            | Step::WindowFocus(_)
            | Step::LaunchAgain(_)
            | Step::PressKeysFor(_)
            | Step::Type(_)
            | Step::InputMethodCommits(_)
            | Step::InputMethod(_)
            | Step::Lifecycle(_)
            | Step::RefuseSaves(_)
            | Step::StorageTakesTime(_)
            | Step::PlaceWindow(_) => unreachable!("input is taken, not checked"),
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

    fn check_block_tops(&self, expected: &[u64]) -> Result<(), String> {
        let expected_text = joined(expected.iter());
        if !self.host.has_drawn_frame() {
            return Err(format!(
                "expected the block tops {expected_text}, but no frame has been drawn"
            ));
        }
        let drawn: Vec<u64> = self
            .host
            .app()
            .drawn_blocks()
            .iter()
            .map(|placed| placed.block_top)
            .collect();
        if drawn == expected {
            return Ok(());
        }
        let drawn_text = if drawn.is_empty() {
            "no blocks".to_owned()
        } else {
            joined(drawn.iter())
        };
        Err(format!(
            "expected the block tops {expected_text}, but the last frame drew {drawn_text}"
        ))
    }

    fn check_list_numbers(&self, expected: &[u32]) -> Result<(), String> {
        let shown = |numbers: &[u32]| {
            if numbers.is_empty() {
                "none".to_owned()
            } else {
                joined(numbers.iter())
            }
        };
        if !self.host.has_drawn_frame() {
            return Err(format!(
                "expected the list numbers {}, but no frame has been drawn",
                shown(expected)
            ));
        }
        let drawn = self.host.app().drawn_list_numbers();
        if drawn == expected {
            return Ok(());
        }
        Err(format!(
            "expected the list numbers {}, but the last frame drew {}",
            shown(expected),
            shown(&drawn)
        ))
    }

    fn check_frame_like(&self, name: &str) -> Result<(), String> {
        let image = self
            .host
            .last_frame_image()
            .map_err(|why| format!("expected a frame like {name}, but {why}"))?
            .ok_or_else(|| format!("expected a frame like {name}, but no frame has been drawn"))?;
        compare_with_stored_image(image, &self.stored_images, name)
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

fn launched_app(
    library_path: &Path,
    launched_at: Time,
    default_text_size: DefaultTextSize,
    recorded: &RecordedStorage,
) -> Result<NotebookApp, String> {
    let storage = start_storage_thread()
        .map_err(|error| format!("the storage thread cannot start: {error}"))?;
    let app = NotebookApp::new(
        recorded.link(storage)?,
        library_path.to_path_buf(),
        launched_at,
        RANDOM_SEED,
    );
    Ok(match default_text_size {
        DefaultTextSize::Pixels(default_text_size) => app.with_default_text_size(default_text_size),
        DefaultTextSize::TheApps => app,
    })
}

fn joined(values: impl Iterator<Item = impl ToString>) -> String {
    values
        .map(|value| value.to_string())
        .collect::<Vec<_>>()
        .join(" ")
}
