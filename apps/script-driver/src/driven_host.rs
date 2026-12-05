use std::cell::{Cell, RefCell};
use std::fs::File;
use std::io::Write as _;
use std::path::Path;
use std::rc::Rc;
use std::time::{Duration, Instant};

use drawing_skia::Image;
use geometry::{Point, Scale, Size};
use host_contract::{
    EventOutcome, Frame, HostAbilities, HostRequest, HostState, KeyEvent, KeyState, Lifecycle,
    Modifiers, PointerButton, RequestId, ScrollAxis, ScrollDelta, ScrollEvent, Scroller,
    ScrollerMotion, ScrollerName, ServiceResult, WindowPlace,
};
use host_driving::driven::{
    DrivenWindow, DrivenWindowOptions, InputMethodEvent, STORED_IMAGES_COMPARED, WheelDelta,
};
use notebook_app::NotebookApp;
use notebook_test_support::{
    DrawnOn, InputMethodInput, LastFrameKept, MousePhase, ScriptHost, WatchedApp, WatchedNotebook,
};

use crate::presented_frames::{PresentedFrames, script_image_of_presented_frame};

/// The host abilities of the host this driver drives.
pub const HOST_ABILITIES: HostAbilities = host_driving::driven::HOST_ABILITIES;

/// The script a driven window runs: its file, the folder its frames, frame log and report go to, and where a step
/// the window cannot take as the platform would is described, after which the script does not count.
pub struct DrivenScript<'a> {
    pub script: &'a Path,
    pub output_folder: &'a Path,
    pub step_not_taken: Rc<RefCell<Option<String>>>,
    pub stored_images_skipped: Rc<Cell<usize>>,
}

/// Opens the platform's host's driven window for the scene's `state` as a script host, for `driven`.
pub fn open_driven_host(
    app: NotebookApp,
    state: HostState,
    driven: &DrivenScript<'_>,
) -> Result<Box<dyn ScriptHost>, String> {
    let mut host = DrivenHost::open(app, state, driven.script, driven.output_folder)?;
    host.step_not_taken = Rc::clone(&driven.step_not_taken);
    host.stored_images_skipped = Rc::clone(&driven.stored_images_skipped);
    Ok(Box::new(host))
}

const WINDOW_TITLE: &str = "Notebook, driven by a script";
const REST_AFTER_THE_LAST_STEP: Duration = Duration::from_millis(500);
const SCREEN_REFRESH: Duration = Duration::from_millis(16);

/// The desktop program's host's driven window as a script host: every step's input goes to the host where the platform's
/// events arrive, and every frame it presents is saved.
pub struct DrivenHost {
    window: DrivenWindow<WatchedApp<LastFrameKept>>,
    report: File,
    frames: PresentedFrames,
    step_not_taken: Rc<RefCell<Option<String>>>,
    stored_images_skipped: Rc<Cell<usize>>,
}

impl DrivenHost {
    /// Opens the window for the scene's `state` with `app` in it, writing its frames, frame log and report into
    /// `output_folder`.
    pub fn open(
        app: NotebookApp,
        state: HostState,
        script: &Path,
        output_folder: &Path,
    ) -> Result<Self, String> {
        let unwritable = |error: std::io::Error| {
            format!("{} cannot be written: {error}", output_folder.display())
        };
        std::fs::create_dir_all(output_folder).map_err(unwritable)?;
        let frame_log = File::create(output_folder.join("frame-log.txt")).map_err(unwritable)?;
        let report = File::create(output_folder.join("report.txt")).map_err(unwritable)?;
        let window = DrivenWindow::open(
            WatchedApp::new(WatchedNotebook::Plain(app), LastFrameKept::default()),
            DrivenWindowOptions {
                title: WINDOW_TITLE.to_owned(),
                surface_size: state.area.size,
                appearance: state.preferences.appearance,
                scale: Some(state.area.scale),
                frame_log: Box::new(frame_log),
            },
        )
        .map_err(|error| format!("the window cannot be opened: {error}"))?;
        let mut host = Self {
            window,
            frames: PresentedFrames::new(output_folder),
            report,
            step_not_taken: Rc::default(),
            stored_images_skipped: Rc::default(),
        };
        host.write_report_header(script);
        let opened = host.window.state();
        if (opened.abilities, opened.preferences) != (state.abilities, state.preferences) {
            return Err(format!(
                "the window opened with the abilities {:?} and the preferences {:?}, but the scene names {:?} and \
                 {:?}",
                opened.abilities, opened.preferences, state.abilities, state.preferences
            ));
        }
        host.write_report(&format!(
            "The app area as the host reports it: {:?}",
            opened.area
        ));
        host.write_report("");
        Ok(host)
    }

    /// Writes `line` to the report.
    pub fn write_report(&mut self, line: &str) {
        if let Err(error) = writeln!(self.report, "{line}") {
            eprintln!("notebook-script-driver: the report cannot be written: {error}");
        }
    }

    fn write_report_header(&mut self, script: &Path) {
        for line in [
            format!("Script: {}", script.display()),
            "Window: a real one, opened by the host's DrivenWindow through the platform's window system, with the \
             program's storage thread; the host's clock moves only with the script"
                .to_owned(),
            "Input: each step's input is given to the host's DrivenWindow, where the platform's events arrive; \
             nothing is posted to the system"
                .to_owned(),
            "Frames: each is the image the host drew and presented to the window, saved as the host presented it; \
             nothing is read back from the screen"
                .to_owned(),
            String::new(),
        ] {
            self.write_report(&line);
        }
    }

    fn save_presented_frame(&mut self) -> Result<(), String> {
        let image = self
            .window
            .last_image()
            .cloned()
            .ok_or_else(|| "the host presented no image".to_owned())?;
        let line = self.frames.take(image)?;
        self.write_report(&line);
        Ok(())
    }

    const fn scale(&self) -> f32 {
        let Scale(scale) = self.window.state().area.scale;
        scale
    }
}

impl Drop for DrivenHost {
    fn drop(&mut self) {
        match self.frames.save_last_frames() {
            Ok(lines) => {
                for line in lines {
                    self.write_report(&line);
                }
            }
            Err(error) => eprintln!("notebook-script-driver: {error}"),
        }
    }
}

impl ScriptHost for DrivenHost {
    fn app(&self) -> &NotebookApp {
        self.window.app().app()
    }

    fn state(&self) -> HostState {
        self.window.state()
    }

    fn refresh(&mut self) -> Result<bool, String> {
        let presented = self
            .window
            .refresh()
            .map_err(|error| error.to_string())?
            .is_some();
        if presented {
            self.save_presented_frame()?;
        }
        Ok(presented)
    }

    fn force_frame(&mut self) -> Result<(), String> {
        self.window
            .force_frame()
            .map_err(|error| error.to_string())?;
        self.save_presented_frame()
    }

    fn pass_thread_wakes(&mut self) {
        self.window.pass_thread_wakes();
    }

    fn advance_time(&mut self, duration: Duration) {
        self.window.advance_time(duration);
        self.write_report(&format!(
            "  the host's clock moved on to {} ms",
            self.window.time().0.as_millis()
        ));
    }

    fn send_scroll(&mut self, scroll: ScrollEvent) -> EventOutcome {
        let scale = self.scale();
        let (x, y) = (
            f64::from(scroll.position.x * scale),
            f64::from(scroll.position.y * scale),
        );
        let delta = match scroll.delta {
            ScrollDelta::Lines(lines) => WheelDelta::Lines {
                x: -lines.x,
                y: -lines.y,
            },
            ScrollDelta::Pixels(pixels) => WheelDelta::DevicePixels {
                x: -f64::from(pixels.x * scale),
                y: -f64::from(pixels.y * scale),
            },
        };
        self.window.move_pointer(x, y);
        self.window.set_modifiers(scroll.modifiers);
        let outcome = self.window.turn_wheel(delta, scroll.phase);
        self.write_report(&format!(
            "  input: DrivenWindow::move_pointer({x}, {y}) and DrivenWindow::turn_wheel({delta:?}, {:?}), in device \
             pixels",
            scroll.phase
        ));
        outcome
    }

    fn turn_platform_wheel(&mut self, scroll: ScrollEvent) -> Result<EventOutcome, String> {
        Ok(self.send_scroll(scroll))
    }

    fn move_scroller(
        &mut self,
        name: ScrollerName,
        scroller_offset: f64,
        motion: ScrollerMotion,
    ) -> EventOutcome {
        let outcome = self.window.move_scroller(name, scroller_offset, motion);
        self.write_report(&format!(
            "  input: DrivenWindow::move_scroller({:?}, {scroller_offset}, {motion:?}), in points",
            name.0
        ));
        let past_an_end = self
            .window
            .scrollers()
            .into_iter()
            .find(|scroller| scroller.name == name)
            .filter(|scroller| scroller_offset < 0.0 || scroller_offset > end_of(scroller));
        if let Some(scroller) = past_an_end {
            let why = format!(
                "the script moves the scroller {:?} to {scroller_offset}, past an end, and the driven window put it \
                 at {}: outside a live scroll the platform holds a scroll view inside its document",
                name.0, scroller.scroller_offset
            );
            self.write_report(&format!("  not taken: {why}"));
            self.step_not_taken.borrow_mut().get_or_insert(why);
        }
        outcome
    }

    fn scrollers(&self) -> Vec<Scroller> {
        self.window.scrollers()
    }

    fn resize_app_area(&mut self, size: Size) -> Result<EventOutcome, String> {
        let outcome = self.window.resize(size);
        self.write_report(&format!(
            "  input: the window asked for an inside of {} by {} pixels, and DrivenWindow::resize told of it",
            size.width, size.height
        ));
        Ok(outcome)
    }

    fn place_window(&mut self, place: WindowPlace) -> Result<EventOutcome, String> {
        let outcome = self.window.place_window(place);
        self.write_report(&format!(
            "  input: the window asked to be placed at {place:?}, and DrivenWindow::report_window told of it"
        ));
        Ok(outcome)
    }

    fn window_place_at_open(&self) -> Option<WindowPlace> {
        self.window.window_place_at_open()
    }

    fn send_mouse(
        &mut self,
        phase: MousePhase,
        position: Point,
        modifiers: Modifiers,
    ) -> EventOutcome {
        let scale = self.scale();
        let (x, y) = (f64::from(position.x * scale), f64::from(position.y * scale));
        self.window.set_modifiers(modifiers);
        let moved = self.window.move_pointer(x, y);
        let (outcome, call) = match phase {
            MousePhase::Press => (
                self.window.press_button(PointerButton::Primary),
                " and DrivenWindow::press_button(Primary)",
            ),
            MousePhase::Release => (
                self.window.release_button(PointerButton::Primary),
                " and DrivenWindow::release_button(Primary)",
            ),
            MousePhase::SecondaryPress => (
                self.window.press_button(PointerButton::Secondary),
                " and DrivenWindow::press_button(Secondary)",
            ),
            MousePhase::SecondaryRelease => (
                self.window.release_button(PointerButton::Secondary),
                " and DrivenWindow::release_button(Secondary)",
            ),
            MousePhase::Move => (moved, ""),
        };
        self.write_report(&format!(
            "  input: DrivenWindow::set_modifiers({modifiers:?}), DrivenWindow::move_pointer({x}, {y}){call}, in device \
             pixels"
        ));
        outcome
    }

    fn send_key(&mut self, key: KeyEvent) -> EventOutcome {
        self.window.set_modifiers(key.modifiers);
        let (outcome, call) = match key.state {
            KeyState::Pressed => (
                self.window.press_key(key.key.clone(), key.text.clone()),
                "press_key",
            ),
            KeyState::Released => (self.window.release_key(key.key.clone()), "release_key"),
        };
        self.write_report(&format!(
            "  input: DrivenWindow::set_modifiers({:?}) and DrivenWindow::{call}({:?})",
            key.modifiers, key.key
        ));
        outcome
    }

    fn commit_text(&mut self, text: &str) -> EventOutcome {
        self.window.commit_text(text);
        self.write_report(&format!("  input: DrivenWindow::commit_text({text:?})"));
        EventOutcome::Handled
    }

    fn use_input_method(&mut self, input: &InputMethodInput) -> Result<EventOutcome, String> {
        let event = match input {
            InputMethodInput::Composes {
                text,
                selection_in_text,
                clauses,
            } if clauses.is_empty() => InputMethodEvent::Preedit {
                text: text.clone(),
                selection: Some((selection_in_text.start.0, selection_in_text.end.0)),
            },
            InputMethodInput::Composes {
                text,
                selection_in_text,
                clauses,
            } => InputMethodEvent::ComposedInClauses {
                text: text.clone(),
                selection: (selection_in_text.start.0, selection_in_text.end.0),
                clauses: clauses.clone(),
            },
            InputMethodInput::EndsComposing => InputMethodEvent::CompositionKept,
            InputMethodInput::DeletesAroundSelection {
                before_bytes,
                after_bytes,
            } => InputMethodEvent::DeleteSurrounding {
                before_bytes: *before_bytes,
                after_bytes: *after_bytes,
            },
            InputMethodInput::Replaces { range, text } => InputMethodEvent::TextReplacing {
                range: (range.start.0, range.end.0),
                text: text.clone(),
            },
        };
        self.write_report(&format!(
            "  input: DrivenWindow::pass_input_method_event({event:?})"
        ));
        self.window
            .pass_input_method_event(event)
            .map_err(|error| error.to_string())?;
        Ok(EventOutcome::Handled)
    }

    fn set_window_focus(&mut self, focused: bool) -> EventOutcome {
        let outcome = self.window.set_focus(focused);
        self.write_report(&format!("  input: DrivenWindow::set_focus({focused})"));
        outcome
    }

    fn send_lifecycle(&mut self, lifecycle: Lifecycle) {
        self.window.send_lifecycle(lifecycle);
        self.write_report(&format!("  input: {lifecycle:?}"));
    }

    fn launch_again(&mut self, app: NotebookApp) -> Result<(), String> {
        self.window
            .launch_again(WatchedApp::new(
                WatchedNotebook::Plain(app),
                LastFrameKept::default(),
            ))
            .map_err(|error| format!("the app could not be launched again: {error}"))?;
        self.write_report(
            "  the app that ran was dropped, and a new one on the same library file started in the same window",
        );
        Ok(())
    }

    fn take_requests(&mut self) -> Vec<HostRequest> {
        self.window.take_requests()
    }

    fn answer_service(
        &mut self,
        id: RequestId,
        result: ServiceResult,
    ) -> Result<EventOutcome, String> {
        let reply = format!("  input: the reply {result:?} to {id:?}");
        let outcome = self.window.answer_service(id, result);
        self.write_report(&reply);
        Ok(outcome)
    }

    fn has_drawn_frame(&self) -> bool {
        self.window.last_image().is_some()
    }

    fn last_frame(&self) -> Option<&Frame> {
        self.window.app().watch().last_frame()
    }

    fn last_frame_image(&self) -> Result<Option<Image>, String> {
        let scale = self.scale();
        if (scale - 1.0).abs() > f32::EPSILON {
            return Err(format!(
                "the host presents frames at a scale of {scale}, and stored images are drawn at one image pixel \
                 per pixel"
            ));
        }
        Ok(self
            .window
            .last_image()
            .map(script_image_of_presented_frame))
    }

    fn last_frame_device_image(&self) -> Result<Option<Image>, String> {
        Ok(self
            .window
            .last_image()
            .map(script_image_of_presented_frame))
    }

    fn frames_drawn_on(&self) -> DrawnOn {
        DrawnOn::GraphicsCard
    }

    fn skip_stored_image(&mut self, name: &str) -> bool {
        if STORED_IMAGES_COMPARED {
            return false;
        }
        self.stored_images_skipped
            .set(self.stored_images_skipped.get() + 1);
        self.write_report(&format!(
            "  the stored image {name} is skipped: the platform draws the glyphs, and a stored image holds \
             FreeType's"
        ));
        true
    }

    fn step_starting(&mut self, line: usize, text: &str) {
        let step = format!("line {line}: {text}");
        self.window.write_to_frame_log(&step);
        self.write_report(&step);
    }

    fn finish(&mut self) -> Result<(), String> {
        let rest = format!(
            "after the last step: {} ms with nothing happening, refreshing as the screen would",
            REST_AFTER_THE_LAST_STEP.as_millis()
        );
        self.window.write_to_frame_log(&rest);
        self.write_report(&rest);
        let until = Instant::now() + REST_AFTER_THE_LAST_STEP;
        let drawn_before = self.window.frames_drawn();
        while Instant::now() < until {
            self.window
                .turn_event_loop(SCREEN_REFRESH)
                .map_err(|error| error.to_string())?;
            if self.refresh()? && self.window.frames_drawn() > drawn_before {
                return Err(format!(
                    "the host presented frame {} while nothing happened",
                    self.frames.presented()
                ));
            }
        }
        self.write_report("  no frame presented");
        Ok(())
    }
}

fn end_of(scroller: &Scroller) -> f64 {
    let visible_length = match scroller.axis {
        ScrollAxis::Vertical => scroller.region.size.height,
        ScrollAxis::Horizontal => scroller.region.size.width,
    };
    (scroller.extent - f64::from(visible_length)).max(0.0)
}
