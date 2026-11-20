use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;
use std::time::Duration;

use drawing_vello::{Image, ImageSize};
use geometry::{Point, Size};
use host_contract::{
    EventOutcome, HostRequest, HostState, KeyEvent, Lifecycle, Modifiers, PointerPhase, RequestId,
    ScrollEvent, ScrollerMotion, ServiceResult, WindowPlace,
};
use host_test::TestHost;
use notebook_app::NotebookApp;
use notebook_model::BlockId;
use notebook_test_support::{InputMethodInput, ScriptHost, run_script_on};

const SCRIPT: &str = "library small
host linux desktop
app area 480 by 360
launched at 2026-09-21 14:13:20

refresh
expect viewport offset 4761
";

pub struct WatchedHost {
    pub host: TestHost<NotebookApp>,
    pub steps: Rc<RefCell<Vec<String>>>,
    pub loaded_at_each_frame: Rc<RefCell<Vec<Vec<BlockId>>>>,
    pub finish_failure: Option<String>,
}

impl ScriptHost for WatchedHost {
    fn app(&self) -> &NotebookApp {
        self.host.app()
    }

    fn state(&self) -> HostState {
        self.host.state()
    }

    fn refresh(&mut self) -> Result<bool, String> {
        let drew = self.host.refresh().is_some();
        if drew {
            self.loaded_at_each_frame
                .borrow_mut()
                .push(self.host.app().loaded_blocks());
        }
        Ok(drew)
    }

    fn force_frame(&mut self) -> Result<(), String> {
        self.host.force_frame();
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

    fn move_scroller(&mut self, offset: f64, motion: ScrollerMotion) -> EventOutcome {
        self.host.move_scroller(offset, motion)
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
        _phase: PointerPhase,
        _position: Point,
        _modifiers: Modifiers,
    ) -> EventOutcome {
        EventOutcome::Ignored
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

    fn last_frame_image(&self) -> Result<Option<Image>, String> {
        Err("this host keeps no images".to_owned())
    }

    fn step_starting(&mut self, line: usize, text: &str) {
        self.steps.borrow_mut().push(format!("{line}: {text}"));
    }

    fn finish(&mut self) -> Result<(), String> {
        self.finish_failure.clone().map_or(Ok(()), Err)
    }
}

fn run_on_watched_host(
    text: &str,
    finish_failure: Option<&str>,
) -> (Result<(), String>, Vec<String>, Vec<String>) {
    let steps = Rc::new(RefCell::new(Vec::new()));
    let mut hosts_opened = Vec::new();
    let result = run_script_on(
        Path::new("watched.script"),
        text,
        &mut |app, state, words| {
            hosts_opened.push(words.to_owned());
            let host: Box<dyn ScriptHost> = Box::new(WatchedHost {
                host: TestHost::new(app, state),
                steps: Rc::clone(&steps),
                loaded_at_each_frame: Rc::default(),
                finish_failure: finish_failure.map(str::to_owned),
            });
            Ok(Some(host))
        },
    );
    let steps = steps.borrow().clone();
    (
        result.map_err(|failure| failure.to_string()),
        hosts_opened,
        steps,
    )
}

#[test]
fn another_host_is_opened_with_the_scene_s_host_and_told_each_step_before_it_is_taken() {
    let (result, hosts_opened, steps) = run_on_watched_host(SCRIPT, None);

    assert_eq!(result, Ok(()));
    assert_eq!(hosts_opened, ["linux desktop"]);
    assert_eq!(steps, ["6: refresh", "7: expect viewport offset 4761"]);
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
    let result = run_script_on(Path::new("unopened.script"), SCRIPT, &mut |_, _, _| {
        Err("the window system is not there".to_owned())
    });

    assert_eq!(
        result.map_err(|failure| failure.to_string()),
        Err("unopened.script:6: the window system is not there".to_owned())
    );
}

struct NudgedImageHost {
    host: TestHost<NotebookApp>,
    channel_difference: u8,
}

impl NudgedImageHost {
    fn nudged_image(&self) -> Option<Image> {
        let image = self.host.last_frame().map(host_test::draw_image)?;
        let size = ImageSize {
            width: image.width(),
            height: image.height(),
        };
        let nudged: Vec<u8> = image
            .premultiplied_rgba()
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|[red, green, blue, alpha]| [red.saturating_sub(1), *green, *blue, *alpha])
            .collect();
        Image::from_premultiplied_rgba(size, &nudged)
    }
}

impl ScriptHost for NudgedImageHost {
    fn app(&self) -> &NotebookApp {
        self.host.app()
    }

    fn state(&self) -> HostState {
        self.host.state()
    }

    fn refresh(&mut self) -> Result<bool, String> {
        Ok(self.host.refresh().is_some())
    }

    fn force_frame(&mut self) -> Result<(), String> {
        self.host.force_frame();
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

    fn move_scroller(&mut self, _offset: f64, _motion: ScrollerMotion) -> EventOutcome {
        EventOutcome::Ignored
    }

    fn resize_app_area(&mut self, _size: Size) -> Result<EventOutcome, String> {
        Err("this host keeps its size".to_owned())
    }

    fn place_window(&mut self, _place: WindowPlace) -> Result<EventOutcome, String> {
        Err("this host keeps its place".to_owned())
    }

    fn window_place_at_open(&self) -> Option<WindowPlace> {
        None
    }

    fn send_mouse(
        &mut self,
        _phase: PointerPhase,
        _position: Point,
        _modifiers: Modifiers,
    ) -> EventOutcome {
        EventOutcome::Ignored
    }

    fn send_key(&mut self, _key: KeyEvent) -> EventOutcome {
        EventOutcome::Ignored
    }

    fn set_window_focus(&mut self, _focused: bool) -> EventOutcome {
        EventOutcome::Ignored
    }

    fn send_lifecycle(&mut self, _lifecycle: Lifecycle) {}

    fn commit_text(&mut self, _text: &str) -> EventOutcome {
        EventOutcome::Ignored
    }

    fn use_input_method(&mut self, _input: &InputMethodInput) -> Result<EventOutcome, String> {
        Err("this host has no input method".to_owned())
    }

    fn launch_again(&mut self, _app: NotebookApp) -> Result<(), String> {
        Err("this host launches once".to_owned())
    }

    fn answer_service(
        &mut self,
        _id: RequestId,
        _result: ServiceResult,
    ) -> Result<EventOutcome, String> {
        Err("this host answers no service".to_owned())
    }

    fn take_requests(&mut self) -> Vec<HostRequest> {
        self.host.take_requests()
    }

    fn has_drawn_frame(&self) -> bool {
        self.host.last_frame().is_some()
    }

    fn last_frame_image(&self) -> Result<Option<Image>, String> {
        Ok(self.nudged_image())
    }

    fn frame_channel_difference(&self) -> u8 {
        self.channel_difference
    }

    fn step_starting(&mut self, _line: usize, _text: &str) {}

    fn finish(&mut self) -> Result<(), String> {
        Ok(())
    }
}

fn run_on_nudged_image_host(channel_difference: u8) -> Result<(), String> {
    let text = format!("{SCRIPT}expect frame like small-library-first-frame\n");
    run_script_on(
        Path::new("scripts/nudged.script"),
        &text,
        &mut |app, state, _| {
            let host: Box<dyn ScriptHost> = Box::new(NudgedImageHost {
                host: TestHost::new(app, state),
                channel_difference,
            });
            Ok(Some(host))
        },
    )
    .map_err(|failure| failure.to_string())
}

#[test]
fn a_frame_like_a_stored_image_may_differ_by_what_the_host_allows() {
    assert_eq!(run_on_nudged_image_host(1), Ok(()));
}

#[test]
fn a_frame_differing_from_a_stored_image_by_more_than_the_host_allows_fails() {
    let result = run_on_nudged_image_host(0);

    assert!(
        result
            .as_ref()
            .is_err_and(|why| why.contains("the last frame differs from the stored image")),
        "{result:?}"
    );
}
