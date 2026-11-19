use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use geometry::{Point, Vector};
use host_contract::{
    EventOutcome, HostRequest, Modifiers, PointerPhase, PointerShape, ScrollDelta, ScrollEvent,
    ScrollPhase, Scrolling,
};
use notebook_app::NotebookApp;
use notebook_model::BlockId;
use notebook_model::Time;
use notebook_store::{Save, ViewportAnchorToSave};
use notebook_store_sqlite::start_storage_thread;

use crate::generated_library::{make_library_file, write_library_file};
use crate::script::library_names::LibraryNames;
use crate::script::scene::{Scene, SceneLibrary};
use crate::script::script_host::ScriptHost;
use crate::script::steps::{
    BlockName, POINTER_SHAPES, PointerStep, SavedAnchor, ScrollerMove, Step,
};
use crate::script::stored_image::compare_with_stored_image;
use crate::script::written_library::written_library;
use crate::script::{Failure, OpenScriptHost};

const LIBRARIES_FOLDER: &str = "/var/tmp/notebook-rust/scripts";

const MOST_REPEATS: u32 = 100_000;

static NEXT_LIBRARY: AtomicU32 = AtomicU32::new(0);

/// A script being run: the app on a script host, and what the steps so far saw of it.
pub struct ScriptRun {
    host: Box<dyn ScriptHost>,
    stored_images: PathBuf,
    last_refresh_drew: Option<bool>,
    last_outcome: Option<EventOutcome>,
    requests: Vec<HostRequest>,
    frame_before_last: Option<DrawnFrame>,
    last_frame: Option<DrawnFrame>,
    names: LibraryNames,
    library_path: PathBuf,
    launched_at: Time,
    pointer_shape: Option<PointerShape>,
}

struct DrawnFrame {
    places_on_screen: Vec<(BlockId, i64)>,
    scrolled_distance: i64,
}

impl ScriptRun {
    /// Makes the scene's library in a new folder and starts the app on it in the host `open_host` opens, failing on
    /// `line` if the library or the host cannot be made.
    pub fn start(
        scene: &Scene,
        line: usize,
        stored_images: &Path,
        open_host: &mut OpenScriptHost<'_>,
    ) -> Result<Self, Failure> {
        let failure = |message: String| Failure { line, message };
        let save = match &scene.library {
            SceneLibrary::Generated(recipe) => recipe.content(),
            SceneLibrary::Written(notes) => written_library(notes)?,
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
        let app = launched_app(&path, scene.launched_at).map_err(failure)?;
        let host = open_host(app, scene.host.state(scene.app_area), scene.host.words())
            .map_err(failure)?;
        let mut run = Self {
            host,
            stored_images: stored_images.to_path_buf(),
            last_refresh_drew: None,
            last_outcome: None,
            requests: Vec::new(),
            frame_before_last: None,
            last_frame: None,
            names,
            library_path: path,
            launched_at: scene.launched_at,
            pointer_shape: None,
        };
        run.take_requests();
        Ok(run)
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
        let app = self.host.app();
        let viewport_offset = app.viewport_offset().unwrap_or(0);
        let frame = DrawnFrame {
            places_on_screen: app
                .drawn_blocks()
                .iter()
                .map(|placed| {
                    let place = i128::from(placed.block_top) - i128::from(viewport_offset);
                    (placed.block, i64::try_from(place).unwrap_or(i64::MAX))
                })
                .collect(),
            scrolled_distance: app.drawn_scrolled_distance(),
        };
        self.frame_before_last = self.last_frame.replace(frame);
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
            Step::MoveScroller { offset, motion } => {
                if self.host.state().abilities.scrolling != Scrolling::HostScroller {
                    return Some(Err(
                        "only a host that owns its scroller has one to move".to_owned()
                    ));
                }
                Ok(self.host.move_scroller(offset, motion))
            }
            Step::AppArea(size) => self.host.resize_app_area(size),
            Step::Pointer(pointer_step, point) => Ok(self.use_mouse(pointer_step, point)),
            Step::WindowFocus(focused) => Ok(self.host.set_window_focus(focused)),
            Step::LaunchAgain(anchor) => return Some(self.launch_again(anchor)),
            _ => return None,
        };
        Some(outcome.map(|outcome| self.last_outcome = Some(outcome)))
    }

    fn use_mouse(&mut self, pointer_step: PointerStep, point: Point) -> EventOutcome {
        match pointer_step {
            PointerStep::Move => self.host.send_mouse(PointerPhase::Move, point),
            PointerStep::Press => self.host.send_mouse(PointerPhase::Down, point),
            PointerStep::Release => self.host.send_mouse(PointerPhase::Up, point),
            PointerStep::Click => {
                let pressed = self.host.send_mouse(PointerPhase::Down, point);
                self.host.send_mouse(PointerPhase::Up, point);
                pressed
            }
        }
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
        let app = launched_app(&self.library_path, self.launched_at)?;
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
            Step::ExpectListNumbers(expected) => self.check_list_numbers(expected),
            Step::ExpectFrameLike(name) => self.check_frame_like(name),
            Step::ExpectScrollerMoves(expected) => self.check_scroller_moves(expected),
            Step::ExpectNoDrift => self.check_no_drift(),
            Step::RepeatUntilNoFrame(_) => unreachable!("a repeat takes the steps it holds"),
            Step::ExpectCaret(block, offset) => self.check_caret(*block, *offset),
            Step::ExpectCaretDrawn(expected) => self.check_caret_drawn(*expected),
            Step::ExpectPointerShape(expected) => self.check_pointer_shape(*expected),
            Step::Refresh
            | Step::ForceFrame
            | Step::Scroll(_)
            | Step::Fingers { .. }
            | Step::MoveScroller { .. }
            | Step::AppArea(_)
            | Step::Wait(_)
            | Step::Pointer(..)
            | Step::WindowFocus(_)
            | Step::LaunchAgain(_) => unreachable!("input is taken, not checked"),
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

    fn check_no_drift(&self) -> Result<(), String> {
        let (Some(before), Some(last)) = (&self.frame_before_last, &self.last_frame) else {
            return Err("expected no drift, but fewer than two frames have been drawn".to_owned());
        };
        let scrolled = last.scrolled_distance - before.scrolled_distance;
        for (index, (block, place)) in (1..).zip(&last.places_on_screen) {
            let Some((_, place_before)) = before
                .places_on_screen
                .iter()
                .find(|(block_before, _)| block_before == block)
            else {
                continue;
            };
            let moved_up = place_before - place;
            if moved_up != scrolled {
                return Err(format!(
                    "expected no drift, but block {index} of the last frame moved {} pixels {} on screen while \
                     scrolling moved the viewport {} pixels {}",
                    moved_up.unsigned_abs(),
                    if moved_up < 0 { "down" } else { "up" },
                    scrolled.unsigned_abs(),
                    if scrolled < 0 { "up" } else { "down" },
                ));
            }
        }
        Ok(())
    }

    fn check_frame_like(&self, name: &str) -> Result<(), String> {
        let image = self
            .host
            .last_frame_image()
            .map_err(|why| format!("expected a frame like {name}, but {why}"))?
            .ok_or_else(|| format!("expected a frame like {name}, but no frame has been drawn"))?;
        compare_with_stored_image(image, &self.stored_images, name)
    }

    fn check_scroller_moves(&mut self, expected: &[ScrollerMove]) -> Result<(), String> {
        let mut asked = Vec::new();
        self.requests.retain(|request| match *request {
            HostRequest::SetScroller {
                extent,
                offset,
                reason,
            } => {
                asked.push(ScrollerMove {
                    offset,
                    extent,
                    reason,
                });
                false
            }
            _ => true,
        });
        if asked == expected {
            return Ok(());
        }
        let said = |moves: &[ScrollerMove]| {
            if moves.is_empty() {
                "none".to_owned()
            } else {
                moves
                    .iter()
                    .map(ScrollerMove::to_string)
                    .collect::<Vec<_>>()
                    .join(", ")
            }
        };
        Err(format!(
            "expected the scroller moves {}, but the app asked for {}",
            said(expected),
            said(&asked)
        ))
    }
}

impl ScriptRun {
    fn check_caret(&self, block: BlockName, offset: usize) -> Result<(), String> {
        let expected = format!("the caret at {block} offset {offset}");
        let expected_block = self.names.block(block)?;
        let Some(selection) = self.host.app().selection() else {
            return Err(format!("expected {expected}, but there is no selection"));
        };
        let Some(caret) = selection.caret_position() else {
            return Err(format!(
                "expected {expected}, but the selection is not a caret"
            ));
        };
        if caret.block == expected_block && caret.offset.get() == offset {
            return Ok(());
        }
        let found = self.names.name_of(caret.block).map_or_else(
            || "a block the library does not name".to_owned(),
            |name| name.to_string(),
        );
        Err(format!(
            "expected {expected}, but it is at {found} offset {}",
            caret.offset.get()
        ))
    }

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

fn launched_app(library_path: &Path, launched_at: Time) -> Result<NotebookApp, String> {
    let storage = start_storage_thread()
        .map_err(|error| format!("the storage thread cannot start: {error}"))?;
    Ok(NotebookApp::new(
        storage,
        library_path.to_path_buf(),
        launched_at,
    ))
}

fn joined(values: impl Iterator<Item = impl ToString>) -> String {
    values
        .map(|value| value.to_string())
        .collect::<Vec<_>>()
        .join(" ")
}
