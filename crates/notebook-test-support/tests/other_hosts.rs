use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;
use std::time::Duration;

use drawing_skia::{Image, ImageSize};
use geometry::{Point, Size, Vector};
use host_contract::{
    EventOutcome, Frame, HostRequest, HostState, KeyEvent, Lifecycle, Modifiers, PointerId,
    PointerPhase, RequestId, ScrollEvent, ScrollerMotion, ScrollerName, ServiceResult, WindowPlace,
};
use host_test::{TestHost, draw_image};
use notebook_app::NotebookApp;
use notebook_model::BlockId;
use notebook_test_support::{
    AnswersKeyStore, DrawnOn, InputMethodInput, MouseLeaveOrCancel, MousePhase, PassedOver,
    ScriptHost, run_script_on,
};

use crate::support::remove_kept_library;

const SCRIPT: &str = "library small
host linux desktop
app area 480 by 360
launched at 2026-09-21 14:13:20

refresh
expect viewport offset 5849
";

pub struct WatchedHost {
    pub host: TestHost<NotebookApp>,
    pub steps: Rc<RefCell<Vec<String>>>,
    pub loaded_at_each_frame: Rc<RefCell<Vec<Vec<BlockId>>>>,
    pub finish_failure: Option<String>,
    pub drawn_image: Option<DrawnImage>,
    /// A frame the host shows to an expectation in place of the one it drew, so that the expectation reads it while the
    /// check after every frame reads the frame the app drew.
    pub planted_frame: Option<Frame>,
    pub frame_change: Option<FrameChange>,
    pub changed_frames: ChangedFrames,
    pub layer_checks: LayerCheckSwitch,
}

/// Whether the runner checks the layer groups of the frames a watched host gives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LayerCheckSwitch {
    On,
    Off,
}

/// A change a watched host makes to each frame the test host draws, given the frame's number from 1, as a host whose
/// drawing differs that way would draw it.
pub type FrameChange = fn(usize, &Frame) -> Frame;

/// The frames a watched host gives after its frame change: how many the test host has drawn, and the last, changed.
#[derive(Default)]
pub struct ChangedFrames {
    pub drawn: usize,
    pub last: Option<Frame>,
}

/// The image a watched host gives of its last frame: the test host's, with each channel of its first pixel lowered by
/// `nudge`, as a host whose renderer differs by that much, and which renderer it says drew it.
#[derive(Clone, Copy, Debug)]
pub struct DrawnImage {
    pub nudge: u8,
    pub drawn_on: DrawnOn,
    /// Whether the host skips comparing its frames with stored images, as one whose platform draws its own glyphs
    /// does.
    pub skips_stored_images: bool,
}

impl WatchedHost {
    fn expectation_being_taken(&self) -> bool {
        self.steps.borrow().last().is_some_and(|step| {
            step.split_once(": ")
                .is_some_and(|(_, text)| text.starts_with("expect"))
        })
    }

    fn change_frame(&mut self) {
        let Some(change) = self.frame_change else {
            return;
        };
        self.changed_frames.drawn += 1;
        let number = self.changed_frames.drawn;
        self.changed_frames.last = self.host.last_frame().map(|frame| change(number, frame));
    }
}

impl AnswersKeyStore for WatchedHost {}

impl ScriptHost for WatchedHost {
    fn app(&self) -> &NotebookApp {
        self.host.app()
    }

    fn caret_rect_answered(
        &mut self,
        offset: host_contract::InputOffset,
    ) -> Option<geometry::Rect> {
        ScriptHost::caret_rect_answered(&mut self.host, offset)
    }

    fn selection_rects_answered(&mut self) -> Option<Vec<geometry::Rect>> {
        ScriptHost::selection_rects_answered(&mut self.host)
    }

    fn checks_layers(&self) -> bool {
        self.layer_checks == LayerCheckSwitch::On
    }

    fn state(&self) -> &HostState {
        self.host.state()
    }

    fn refresh(&mut self) -> Result<bool, String> {
        let drew = self.host.refresh().is_some();
        if drew {
            self.change_frame();
            self.loaded_at_each_frame
                .borrow_mut()
                .push(self.host.app().loaded_blocks());
        }
        Ok(drew)
    }

    fn force_frame(&mut self) -> Result<(), String> {
        self.host.force_frame();
        self.change_frame();
        Ok(())
    }

    fn pass_thread_wakes(&mut self) {
        self.host.pass_thread_wakes();
    }

    fn advance_time(&mut self, duration: Duration) {
        self.host.advance_time(duration);
    }

    fn send_scroll(&mut self, scroll: ScrollEvent) -> EventOutcome {
        self.host.send_scroll(scroll)
    }

    fn move_scroller(
        &mut self,
        name: ScrollerName,
        scroller_offset: f64,
        motion: ScrollerMotion,
    ) -> EventOutcome {
        self.host.move_scroller(name, scroller_offset, motion)
    }

    fn resize_app_area(&mut self, _size: Size) -> Result<EventOutcome, String> {
        Err("this host keeps its size".to_owned())
    }

    fn place_window(&mut self, _place: WindowPlace) -> Result<EventOutcome, String> {
        Err("this host keeps its window where it is".to_owned())
    }

    fn window_place_at_open(&self) -> Option<WindowPlace> {
        None
    }

    fn send_mouse(
        &mut self,
        phase: MousePhase,
        position: Point,
        modifiers: Modifiers,
    ) -> EventOutcome {
        ScriptHost::send_mouse(&mut self.host, phase, position, modifiers)
    }

    fn send_mouse_leave_or_cancel(
        &mut self,
        leave_or_cancel: MouseLeaveOrCancel,
        position: Point,
    ) -> Result<EventOutcome, String> {
        ScriptHost::send_mouse_leave_or_cancel(&mut self.host, leave_or_cancel, position)
    }

    fn pan_platform_finger(
        &mut self,
        start: Point,
        movement: Vector,
    ) -> Result<EventOutcome, String> {
        ScriptHost::pan_platform_finger(&mut self.host, start, movement)
    }

    fn send_finger(
        &mut self,
        pointer: PointerId,
        phase: PointerPhase,
        position: Point,
    ) -> Result<EventOutcome, String> {
        ScriptHost::send_finger(&mut self.host, pointer, phase, position)
    }

    fn send_key(&mut self, key: KeyEvent) -> EventOutcome {
        self.host.send_key(key).unwrap_or(EventOutcome::Ignored)
    }

    fn set_window_focus(&mut self, focused: bool) -> EventOutcome {
        self.host.set_window_focus(focused)
    }

    fn send_lifecycle(&mut self, lifecycle: Lifecycle) {
        self.host.send_lifecycle(lifecycle);
    }

    fn commit_text(&mut self, text: &str) -> EventOutcome {
        self.host.commit_text(text);
        EventOutcome::Handled
    }

    fn use_input_method(&mut self, _input: &InputMethodInput) -> Result<EventOutcome, String> {
        Err("this host has no input method".to_owned())
    }

    fn launch_again(&mut self, _app: NotebookApp) -> Result<(), String> {
        Err("this host launches once".to_owned())
    }

    fn answer_service(
        &mut self,
        id: RequestId,
        result: ServiceResult,
    ) -> Result<EventOutcome, String> {
        Ok(self.host.answer_service(id, result))
    }

    fn take_requests(&mut self) -> Vec<HostRequest> {
        self.host.take_requests()
    }

    fn has_drawn_frame(&self) -> bool {
        self.host.last_frame().is_some()
    }

    fn last_frame(&self) -> Option<&Frame> {
        self.planted_frame
            .as_ref()
            .filter(|_| self.expectation_being_taken())
            .or(self.changed_frames.last.as_ref())
            .or_else(|| self.host.last_frame())
    }

    fn last_frame_image(&self) -> Result<Option<Image>, String> {
        let drawn = self.drawn_image.ok_or("this host keeps no images")?;
        Ok(self
            .host
            .last_frame()
            .map(|frame| nudged(&draw_image(frame), drawn.nudge)))
    }

    fn last_frame_device_image(&self) -> Result<Option<Image>, String> {
        Err("this host keeps no images at its scale".to_owned())
    }

    fn frames_drawn_on(&self) -> DrawnOn {
        self.drawn_image
            .map_or(DrawnOn::Processor, |drawn| drawn.drawn_on)
    }

    fn skip_stored_image(&mut self, name: &str) -> bool {
        let skips = self
            .drawn_image
            .is_some_and(|drawn| drawn.skips_stored_images);
        if skips {
            self.steps
                .borrow_mut()
                .push(format!("skipped the stored image {name}"));
        }
        skips
    }

    fn step_starting(&mut self, line: usize, text: &str) {
        self.steps.borrow_mut().push(format!("{line}: {text}"));
    }

    fn finish(&mut self) -> Result<(), String> {
        self.finish_failure.clone().map_or(Ok(()), Err)
    }
}

fn nudged(image: &Image, nudge: u8) -> Image {
    let mut pixels = image.premultiplied_rgba().to_vec();
    for pixel in pixels.as_chunks_mut::<4>().0 {
        for channel in &mut pixel[..3] {
            *channel = channel.saturating_sub(nudge);
        }
    }
    let size = ImageSize {
        width: image.width(),
        height: image.height(),
    };
    Image::from_premultiplied_rgba(size, &pixels).expect("the pixels fill the image")
}

fn run_on_watched_host(
    text: &str,
    finish_failure: Option<&str>,
) -> (Result<Option<PassedOver>, String>, Vec<String>, Vec<String>) {
    run_on_watched_host_drawing(Path::new("watched.script"), text, finish_failure, None)
}

fn run_on_watched_host_drawing(
    script: &Path,
    text: &str,
    finish_failure: Option<&str>,
    drawn_image: Option<DrawnImage>,
) -> (Result<Option<PassedOver>, String>, Vec<String>, Vec<String>) {
    let steps = Rc::new(RefCell::new(Vec::new()));
    let mut hosts_opened = Vec::new();
    let result = run_script_on(script, text, &mut |app, state, words, _| {
        hosts_opened.push(words.to_owned());
        let host: Box<dyn ScriptHost> = Box::new(WatchedHost {
            host: TestHost::new(app, state),
            steps: Rc::clone(&steps),
            loaded_at_each_frame: Rc::default(),
            finish_failure: finish_failure.map(str::to_owned),
            drawn_image,
            planted_frame: None,
            frame_change: None,
            changed_frames: ChangedFrames::default(),
            layer_checks: LayerCheckSwitch::Off,
        });
        Ok(Some(host))
    });
    let steps = steps.borrow().clone();
    (
        result.map_err(|failure| {
            remove_kept_library(&failure);
            failure.to_string()
        }),
        hosts_opened,
        steps,
    )
}

#[test]
fn another_host_is_opened_with_the_scene_s_host_and_told_each_step_before_it_is_taken() {
    let (result, hosts_opened, steps) = run_on_watched_host(SCRIPT, None);

    assert_eq!(result, Ok(None));
    assert_eq!(hosts_opened, ["linux desktop"]);
    assert_eq!(steps, ["6: refresh", "7: expect viewport offset 5849"]);
}

#[test]
fn a_host_that_fails_after_the_last_step_fails_the_script_on_its_last_line() {
    let (result, _, _) = run_on_watched_host(SCRIPT, Some("a frame was presented"));

    assert_eq!(
        result,
        Err("watched.script:7: after the last step, a frame was presented".to_owned())
    );
}

#[test]
fn a_host_that_cannot_take_a_step_fails_that_step() {
    let text =
        format!("{SCRIPT}app area 300 by 200\nexpect frame like small-library-first-frame\n");

    let (result, _, _) = run_on_watched_host(&text, None);

    assert_eq!(
        result,
        Err("watched.script:8: this host keeps its size".to_owned())
    );
}

#[test]
fn a_host_that_cannot_be_opened_fails_the_first_step() {
    let result = run_script_on(Path::new("unopened.script"), SCRIPT, &mut |_, _, _, _| {
        Err("the window system is not there".to_owned())
    });

    assert_eq!(
        result.map_err(|failure| failure.to_string()),
        Err("unopened.script:6: the window system is not there".to_owned())
    );
}

#[test]
fn a_host_is_told_the_first_step_only_the_test_host_can_take() {
    let text = format!("{SCRIPT}window grows never\nappearance changes to dark\n");
    let mut told = Vec::new();

    let result = run_script_on(Path::new("told.script"), &text, &mut |_, _, words, step| {
        told.push((words.to_owned(), step.map(str::to_owned)));
        Ok(None)
    });

    assert_eq!(result, Ok(None));
    assert_eq!(
        told,
        [(
            "linux desktop".to_owned(),
            Some("window grows never".to_owned())
        )]
    );
}

const FIRST_FRAME_SCRIPT: &str = "library small
host linux desktop
app area 480 by 360
launched at 2026-09-21 14:13:20

refresh
expect frame like small-library-first-frame
";

#[test]
fn a_frame_from_the_graphics_card_may_differ_from_its_stored_image_by_four_in_every_pixel_and_one_from_the_processor_not_at_all()
 {
    let drawn = |nudge, drawn_on| {
        Some(DrawnImage {
            nudge,
            drawn_on,
            skips_stored_images: false,
        })
    };
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("scripts/watched.script");
    let result =
        |drawn_image| run_on_watched_host_drawing(&script, FIRST_FRAME_SCRIPT, None, drawn_image).0;

    let graphics_card_within = result(drawn(4, DrawnOn::GraphicsCard));
    let graphics_card_beyond = result(drawn(5, DrawnOn::GraphicsCard));
    let processor_beyond = result(drawn(1, DrawnOn::Processor));

    assert_eq!(graphics_card_within, Ok(None));
    for beyond in [graphics_card_beyond, processor_beyond] {
        assert!(beyond.is_err_and(|failure| failure.contains("differs from the stored image")));
    }
}

#[test]
fn a_host_that_skips_stored_images_passes_a_frame_unlike_its_stored_image_and_is_told_which() {
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("scripts/watched.script");
    let drawn = DrawnImage {
        nudge: 200,
        drawn_on: DrawnOn::GraphicsCard,
        skips_stored_images: true,
    };

    let (result, _, steps) =
        run_on_watched_host_drawing(&script, FIRST_FRAME_SCRIPT, None, Some(drawn));

    assert_eq!(result, Ok(None));
    assert_eq!(
        steps,
        [
            "6: refresh",
            "7: expect frame like small-library-first-frame",
            "skipped the stored image small-library-first-frame",
        ]
    );
}

#[test]
fn a_host_that_skips_stored_images_still_fails_a_frame_like_one_before_any_frame_is_drawn() {
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("scripts/watched.script");
    let drawn = DrawnImage {
        nudge: 0,
        drawn_on: DrawnOn::GraphicsCard,
        skips_stored_images: true,
    };
    let text = FIRST_FRAME_SCRIPT.replace("refresh\n", "");

    let (result, _, _) = run_on_watched_host_drawing(&script, &text, None, Some(drawn));

    assert_eq!(
        result,
        Err(format!(
            "{}:6: expected a frame like small-library-first-frame, but no frame has been drawn",
            script.display()
        ))
    );
}

#[test]
fn another_host_passes_over_a_page_of_controls_and_says_so() {
    let text = "controls menu\nhost linux desktop\napp area 400 by 300\n\nrefresh\n";
    let mut opened = 0;

    let result = run_script_on(Path::new("page.script"), text, &mut |_, _, _, _| {
        opened += 1;
        Ok(None)
    });

    assert_eq!(result, Ok(Some(PassedOver::PageOfControls)));
    assert_eq!(opened, 0);
}

#[test]
fn another_host_passes_over_a_script_of_several_devices_and_says_so() {
    let text = "devices A B\nnote\n  body \"Groceries\"\nhost linux desktop\napp area 1200 by 800\n\
                launched at 2026-01-01 12:00:00\n\non A: refresh\n";
    let mut opened = 0;

    let result = run_script_on(Path::new("devices.script"), text, &mut |_, _, _, _| {
        opened += 1;
        Ok(None)
    });

    assert_eq!(result, Ok(Some(PassedOver::SeveralDevices)));
    assert_eq!(opened, 0);
}

#[test]
fn another_host_passes_over_a_script_kept_on_the_test_host_and_says_so() {
    let text = "note\n  body \"Groceries\"\nhost linux desktop\napp area 480 by 720\nlaunched at 2026-01-01 12:00:00\n\
                test host only\n\nrefresh\nexpect frame\n";
    let mut opened = 0;

    let result = run_script_on(Path::new("kept.script"), text, &mut |_, _, _, _| {
        opened += 1;
        Ok(None)
    });

    assert_eq!(result, Ok(Some(PassedOver::KeptOnTheTestHost)));
    assert_eq!(opened, 0);
}
