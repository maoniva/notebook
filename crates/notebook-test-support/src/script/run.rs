use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use geometry::Point;
use host_contract::{
    EventOutcome, HostRequest, Modifiers, ScrollDelta, ScrollEvent, ScrollPhase, Scrolling,
};
use host_test::{TestHost, draw_image};
use notebook_app::NotebookApp;
use notebook_store_sqlite::start_storage_thread;

use crate::generated_library::make_library_file;
use crate::script::Failure;
use crate::script::scene::{Scene, SceneLibrary};
use crate::script::steps::{ScrollerMove, Step};
use crate::script::stored_image::compare_with_stored_image;
use crate::script::written_library::written_library;

const LIBRARIES_FOLDER: &str = "/var/tmp/notebook-rust/scripts";

static NEXT_LIBRARY: AtomicU32 = AtomicU32::new(0);

/// A script being run: the app on the test host, and what the steps so far saw of it.
#[derive(Debug)]
pub struct ScriptRun {
    host: TestHost<NotebookApp>,
    stored_images: PathBuf,
    last_refresh_drew: Option<bool>,
    last_outcome: Option<EventOutcome>,
    requests: Vec<HostRequest>,
}

impl ScriptRun {
    /// Makes the scene's library in a new folder and starts the app on it, failing on `line` if the library cannot
    /// be made.
    pub fn start(scene: &Scene, line: usize, stored_images: &Path) -> Result<Self, Failure> {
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
        make_library_file(save, &path)
            .map_err(|error| failure(format!("the library cannot be made: {error}")))?;
        let storage = start_storage_thread()
            .map_err(|error| failure(format!("the storage thread cannot start: {error}")))?;
        let app = NotebookApp::new(storage, path, scene.launched_at);
        let mut run = Self {
            host: TestHost::new(app, scene.host.state(scene.app_area)),
            stored_images: stored_images.to_path_buf(),
            last_refresh_drew: None,
            last_outcome: None,
            requests: Vec::new(),
        };
        run.requests.extend(run.host.take_requests());
        Ok(run)
    }

    /// Takes one step, saying what differed if it is not met.
    pub fn take(&mut self, step: &Step) -> Result<(), String> {
        let taken = self.take_input(step).unwrap_or_else(|| self.check(step));
        self.requests.extend(self.host.take_requests());
        taken
    }

    fn take_input(&mut self, step: &Step) -> Option<Result<(), String>> {
        let outcome = match *step {
            Step::Refresh => {
                self.last_refresh_drew = Some(self.host.refresh().is_some());
                return Some(Ok(()));
            }
            Step::ForceFrame => {
                self.host.force_frame();
                return Some(Ok(()));
            }
            Step::Wait(duration) => {
                self.host.advance_time(duration);
                return Some(Ok(()));
            }
            Step::Scroll(delta) => self.scroll(delta),
            Step::MoveScroller { offset, motion } => {
                if self.host.state().abilities.scrolling != Scrolling::HostScroller {
                    return Some(Err(
                        "only a host that owns its scroller has one to move".to_owned()
                    ));
                }
                Ok(self.host.move_scroller(offset, motion))
            }
            Step::AppArea(size) => {
                let mut state = self.host.state();
                state.area.size = size;
                Ok(self.host.set_state(state))
            }
            _ => return None,
        };
        Some(outcome.map(|outcome| self.last_outcome = Some(outcome)))
    }

    fn scroll(&mut self, delta: ScrollDelta) -> Result<EventOutcome, String> {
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
            phase: ScrollPhase::Wheel,
            position: middle,
            modifiers: Modifiers::NONE,
        }))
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
            Step::Refresh
            | Step::ForceFrame
            | Step::Scroll(_)
            | Step::MoveScroller { .. }
            | Step::AppArea(_)
            | Step::Wait(_) => unreachable!("input is taken, not checked"),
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
        if self.host.last_frame().is_none() {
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
        if self.host.last_frame().is_none() {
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
        let frame = self
            .host
            .last_frame()
            .ok_or_else(|| format!("expected a frame like {name}, but no frame has been drawn"))?;
        compare_with_stored_image(draw_image(frame), &self.stored_images, name)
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

fn joined(values: impl Iterator<Item = impl ToString>) -> String {
    values
        .map(|value| value.to_string())
        .collect::<Vec<_>>()
        .join(" ")
}
