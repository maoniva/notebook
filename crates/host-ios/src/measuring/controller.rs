//! The measuring screen and the two passes, on UIKit. It is throwaway code for one measured run.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use drawing_vello::measuring::wait_for_graphics_card;
use geometry::Point;
use host_contract::{Modifiers, PointerButton, PointerEvent, PointerId, PointerKind, PointerPhase};
use objc2::rc::{Retained, Weak};
use objc2::runtime::{AnyClass, AnyObject, Sel};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, Message, define_class, msg_send, sel};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_foundation::{
    NSObject, NSObjectProtocol, NSRunLoop, NSRunLoopCommonModes, NSString, NSTimer,
};
use objc2_quartz_core::CADisplayLink;
use objc2_ui_kit::{
    NSTextAlignment, UIApplication, UIButton, UIButtonType, UIColor, UIControlEvents,
    UIControlState, UIFont, UILabel, UIPasteboard, UIScrollView, UIView, UIViewAutoresizing,
};

use super::device::{device_json, footprint_megabytes};
use super::plan::{LinkRates, Part, Step, self_driving_steps};
use super::posting::post_json;
use super::records::{
    Section, begin_section, end_section, frames_in_section, json_of_post, json_string, note_cause,
    note_tick, text_of_summaries,
};
use super::{MeasuringOptions, options};
use crate::frame_drawing::measured::{
    TestDraw, drop_textures, keep_frame, kept_frame_count, request, texture_count,
};
use crate::refresh_rate::moving_display_link;
use crate::scroll_view::HostScrollView;

const PAN_SECONDS: f64 = 0.6;
const SETTLED_AFTER: Duration = Duration::from_millis(400);
const LONGEST_SETTLING: Duration = Duration::from_secs(3);
const SCROLL_REFRESHES: u32 = 300;
const LONGEST_SCROLL_REACH: f64 = 6000.0;
const COMPOSE_WIDTHS_A_SECOND: f64 = 2.0;
const POLL_SECONDS: f64 = 0.25;
const STARTS_ITSELF_AFTER: Duration = Duration::from_secs(4);
const FINGER: PointerId = PointerId(7);
const BY_HAND_WORDS: &str = "Run by hand: swipe the notes sidebar open and closed ten times, swipe the \
    info sidebar open and closed five times, scroll the notebook for ten seconds, open the notes sidebar and \
    scroll the note list for ten seconds, then press Done at the top right.";

thread_local! {
    static CONTROLLER: RefCell<Option<Retained<MeasuringController>>> = const { RefCell::new(None) };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pass {
    Itself,
    ByHand,
}

impl Pass {
    const fn words(self) -> &'static str {
        match self {
            Self::Itself => "itself",
            Self::ByHand => "by-hand",
        }
    }
}

struct PanRun {
    to: Part,
    rates: LinkRates,
    from_x: f64,
    to_x: f64,
    y: f64,
    started: Instant,
    lifted: Option<Instant>,
    frames_seen: usize,
    last_frame: Instant,
}

struct ScrollRun {
    view: Retained<UIScrollView>,
    start: CGPoint,
    reach: f64,
    points_per_second: f64,
    started: Instant,
    refreshes: u32,
}

struct DrawRun {
    composes: bool,
    frames: u32,
    drawn: u32,
    started: Instant,
}

enum Active {
    Rest(Instant),
    Pan(PanRun),
    Scroll(ScrollRun),
    Draws(DrawRun),
}

struct State {
    options: MeasuringOptions,
    device: String,
    shortest_refresh_ms: f64,
    launched: Instant,
    run: String,
    pass: Option<Pass>,
    steps: VecDeque<Step>,
    active: Option<Active>,
    rates: LinkRates,
    sections: Vec<Section>,
    sections_posted: usize,
    parts_posted: usize,
    numbers: Vec<(String, f64)>,
    problems: Vec<String>,
    results: Receiver<(String, Result<String, String>)>,
    sender: Sender<(String, Result<String, String>)>,
    whole: Option<String>,
    whole_sent: Option<Result<String, String>>,
    said: Vec<String>,
}

fn finger(phase: PointerPhase, x: f64, y: f64) -> PointerEvent {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a point of the screen fits a float"
    )]
    let position = Point::new(x as f32, y as f32);
    PointerEvent {
        pointer: FINGER,
        kind: PointerKind::Finger,
        phase,
        position,
        button: matches!(phase, PointerPhase::Down | PointerPhase::Up)
            .then_some(PointerButton::Primary),
        modifiers: Modifiers::NONE,
    }
}

/// Where a point that moves `travelled` back and forth over `reach` is.
fn back_and_forth(travelled: f64, reach: f64) -> f64 {
    if reach <= 0.0 {
        return 0.0;
    }
    let along = travelled % (2.0 * reach);
    if along <= reach {
        along
    } else {
        2.0 * reach - along
    }
}

impl State {
    fn new(options: MeasuringOptions) -> Self {
        let (device, shortest_refresh_ms) = device_json();
        let (sender, results) = channel();
        Self {
            options,
            device,
            shortest_refresh_ms,
            launched: Instant::now(),
            run: String::new(),
            pass: None,
            steps: VecDeque::new(),
            active: None,
            rates: LinkRates::Plain,
            sections: Vec::new(),
            sections_posted: 0,
            parts_posted: 0,
            numbers: Vec::new(),
            problems: Vec::new(),
            results,
            sender,
            whole: None,
            whole_sent: None,
            said: Vec::new(),
        }
    }

    fn begin(&mut self, pass: Pass) {
        let since_epoch = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| since.as_secs());
        self.run = format!("run-{since_epoch}");
        self.pass = Some(pass);
        self.sections.clear();
        self.sections_posted = 0;
        self.parts_posted = 0;
        self.numbers.clear();
        self.problems.clear();
        self.whole = None;
        self.whole_sent = None;
        self.said.clear();
        self.active = None;
        self.rates = LinkRates::Plain;
        self.steps = match pass {
            Pass::Itself => self_driving_steps().into(),
            Pass::ByHand => VecDeque::new(),
        };
    }

    fn json_of(&self, post: &str, sections: &[Section]) -> String {
        let problems: Vec<String> = self
            .problems
            .iter()
            .map(|problem| json_string(problem))
            .collect();
        let pass = self.pass.map_or("none", Pass::words);
        json_of_post(
            &[
                ("build", json_string(&self.options.build)),
                ("run", json_string(&self.run)),
                ("pass", json_string(pass)),
                ("post", json_string(post)),
                ("device", self.device.clone()),
                ("problems", format!("[{}]", problems.join(","))),
            ],
            &self.numbers,
            sections,
            self.shortest_refresh_ms,
        )
    }

    fn send(&self, name: String, json: String) {
        let (listener, sender) = (self.options.listener.clone(), self.sender.clone());
        let _ = std::thread::Builder::new()
            .name("measuring post".to_owned())
            .spawn(move || {
                let result = post_json(&listener, &name, &json);
                let _ = sender.send((name, result));
            });
    }

    fn post_so_far(&mut self) {
        self.parts_posted += 1;
        let post = format!("part-{:02}", self.parts_posted);
        let json = self.json_of(&post, &self.sections[self.sections_posted..]);
        self.sections_posted = self.sections.len();
        let pass = self.pass.map_or("none", Pass::words);
        self.send(format!("{}-{pass}-{post}", self.run), json);
    }

    fn post_whole(&mut self) {
        let json = self.json_of("whole", &self.sections);
        let pass = self.pass.map_or("none", Pass::words);
        self.send(format!("{}-{pass}-whole", self.run), json.clone());
        self.whole = Some(json);
        self.whole_sent = None;
    }

    fn keep_section(&mut self) {
        if let Some(section) = end_section() {
            self.sections.push(section);
        }
    }

    fn take_results(&mut self) -> bool {
        let mut any = false;
        while let Ok((name, result)) = self.results.try_recv() {
            any = true;
            match &result {
                Ok(answer) => self.said.push(format!("Sent {name}: {answer}")),
                Err(error) => self.said.push(format!("NOT sent {name}: {error}")),
            }
            if name.ends_with("-whole") {
                self.whole_sent = Some(result);
            }
        }
        any
    }

    fn words(&self) -> String {
        let Some(whole) = self.whole.as_ref() else {
            return format!(
                "Notebook measuring build\n{}\nThe numbers go to {} on the tailnet.\n\nRun by itself: about two \
                 minutes, with no touch. Leave the phone awake and still until this screen comes back.\n\n{}",
                self.options.build, self.options.listener, BY_HAND_WORDS
            );
        };
        let sent = match &self.whole_sent {
            None => "Sending the numbers…".to_owned(),
            Some(Ok(answer)) => format!("The numbers were sent: {answer}"),
            Some(Err(error)) => format!(
                "The numbers were NOT sent: {error}\nPress Send again, or Copy the numbers and paste them \
                 somewhere they can be read."
            ),
        };
        let mut words = format!("{sent}\n{} bytes of numbers.\n", whole.len());
        for problem in &self.problems {
            words.push_str(problem);
            words.push('\n');
        }
        words.push_str(&text_of_summaries(
            &self.numbers,
            &self.sections,
            self.shortest_refresh_ms,
        ));
        words.chars().take(2400).collect()
    }

    /// Runs one refresh of the pass that drives itself, and says whether the pass goes on.
    fn refresh(&mut self, scroll_view: &HostScrollView) -> bool {
        if let Some(active) = self.active.take() {
            self.active = self.go_on(active, scroll_view);
            return true;
        }
        while let Some(step) = self.steps.pop_front() {
            self.active = self.start(step, scroll_view);
            if self.active.is_some() {
                return true;
            }
        }
        false
    }

    fn start(&mut self, step: Step, scroll_view: &HostScrollView) -> Option<Active> {
        match step {
            Step::Rest(seconds) => Some(Active::Rest(
                Instant::now() + Duration::from_secs_f64(seconds),
            )),
            Step::Footprint(label) => {
                match footprint_megabytes() {
                    Some(megabytes) => self
                        .numbers
                        .push((format!("footprint in megabytes, {label}"), megabytes)),
                    None => self
                        .problems
                        .push(format!("No footprint was given {label}.")),
                }
                None
            }
            Step::Pan {
                to,
                from_fraction,
                to_fraction,
                rates,
            } => {
                if self.rates != rates {
                    self.rates = rates;
                    self.steps.push_front(step);
                    return Some(Active::Rest(Instant::now() + Duration::from_millis(300)));
                }
                let size = scroll_view.bounds().size;
                let run = PanRun {
                    to,
                    rates,
                    from_x: size.width * from_fraction,
                    to_x: size.width * to_fraction,
                    y: size.height * 0.5,
                    started: Instant::now(),
                    lifted: None,
                    frames_seen: 0,
                    last_frame: Instant::now(),
                };
                begin_section(&format!("pan to {}, fed by {}", to.words(), rates.words()));
                note_cause("driven finger");
                scroll_view.send_pointer_for_measuring(finger(
                    PointerPhase::Down,
                    run.from_x,
                    run.y,
                ));
                Some(Active::Pan(run))
            }
            Step::KeepFrame(part) => {
                match scroll_view.last_presented_frame() {
                    Some(frame) => keep_frame(frame),
                    None => self.problems.push(format!(
                        "No frame was on screen to keep as {}.",
                        part.words()
                    )),
                }
                None
            }
            Step::ScrollNotebook(points_per_second) => {
                if self.rates != LinkRates::Moving {
                    self.rates = LinkRates::Moving;
                    self.steps.push_front(step);
                    return Some(Active::Rest(Instant::now() + Duration::from_millis(300)));
                }
                let view: &UIScrollView = scroll_view;
                Some(self.start_scroll(view.retain(), "the notebook view", points_per_second))
            }
            Step::ScrollNoteList(points_per_second) => {
                let Some(view) = scroll_view.tallest_child_scroll_view() else {
                    self.problems
                        .push("No note list was found to scroll.".to_owned());
                    return None;
                };
                Some(self.start_scroll(view, "the note list", points_per_second))
            }
            Step::DrawKeptTextures => {
                let drawn = scroll_view
                    .with_drawing_for_measuring(|drawing, size| {
                        drawing.keep_textures_of_kept_frames(size)
                    })
                    .unwrap_or_else(|| Err("the host was busy".to_owned()));
                match drawn {
                    Ok(times) => {
                        for (place, spent) in times.iter().enumerate() {
                            self.numbers.push((
                                format!(
                                    "milliseconds to draw kept frame {} into a texture",
                                    place + 1
                                ),
                                spent.as_secs_f64() * 1000.0,
                            ));
                        }
                    }
                    Err(why) => self
                        .problems
                        .push(format!("The kept textures were not drawn: {why}.")),
                }
                None
            }
            Step::Compose {
                frames,
                waits_for_graphics_card,
            } => {
                if texture_count() == 0 {
                    self.problems
                        .push("No texture was kept, so nothing was composed.".to_owned());
                    return None;
                }
                wait_for_graphics_card(waits_for_graphics_card);
                let times = if waits_for_graphics_card {
                    ", waiting for the graphics card before presenting"
                } else {
                    ""
                };
                begin_section(&format!(
                    "composing {} kept full-screen textures at moving offsets{times}",
                    texture_count()
                ));
                Some(Active::Draws(DrawRun {
                    composes: true,
                    frames,
                    drawn: 0,
                    started: Instant::now(),
                }))
            }
            Step::Redraw {
                frames,
                waits_for_graphics_card,
            } => {
                if kept_frame_count() == 0 {
                    self.problems
                        .push("No frame was kept, so none was redrawn.".to_owned());
                    return None;
                }
                wait_for_graphics_card(waits_for_graphics_card);
                let how = if waits_for_graphics_card {
                    ", waiting for the graphics card before presenting"
                } else {
                    ""
                };
                begin_section(&format!(
                    "full redraw of the app area with nothing kept{how}"
                ));
                Some(Active::Draws(DrawRun {
                    composes: false,
                    frames,
                    drawn: 0,
                    started: Instant::now(),
                }))
            }
            Step::HoldTextures(count) => {
                let held = scroll_view
                    .with_drawing_for_measuring(|drawing, size| drawing.hold_textures(count, size))
                    .unwrap_or_else(|| Err("the host was busy".to_owned()));
                if let Err(why) = held {
                    self.problems
                        .push(format!("{count} textures were not held: {why}."));
                }
                #[expect(clippy::cast_precision_loss, reason = "a handful of textures")]
                self.numbers.push((
                    format!("textures held when {count} were asked for"),
                    texture_count() as f64,
                ));
                None
            }
            Step::DropTextures => {
                drop_textures();
                None
            }
            Step::PostSoFar => {
                self.post_so_far();
                None
            }
        }
    }

    fn start_scroll(
        &mut self,
        view: Retained<UIScrollView>,
        what: &str,
        points_per_second: f64,
    ) -> Active {
        let start = view.contentOffset();
        let furthest = view.contentSize().height - view.bounds().size.height;
        let reach = (furthest - start.y).clamp(0.0, LONGEST_SCROLL_REACH);
        self.numbers.push((
            format!("points {what} can scroll in its measured run"),
            reach,
        ));
        begin_section(&format!(
            "scrolling {what} at {points_per_second:.0} points a second, fed by {}",
            self.rates.words()
        ));
        Active::Scroll(ScrollRun {
            view,
            start,
            reach,
            points_per_second,
            started: Instant::now(),
            refreshes: 0,
        })
    }

    fn go_on(&mut self, active: Active, scroll_view: &HostScrollView) -> Option<Active> {
        match active {
            Active::Rest(until) => (Instant::now() < until).then_some(Active::Rest(until)),
            Active::Pan(run) => self.go_on_panning(run, scroll_view),
            Active::Scroll(mut run) => {
                run.refreshes += 1;
                let travelled = run.points_per_second * run.started.elapsed().as_secs_f64();
                let y = run.start.y + back_and_forth(travelled, run.reach);
                note_cause("driven scroll");
                run.view.setContentOffset(CGPoint::new(run.start.x, y));
                if run.refreshes < SCROLL_REFRESHES {
                    return Some(Active::Scroll(run));
                }
                self.keep_section();
                run.view.setContentOffset(run.start);
                None
            }
            Active::Draws(mut run) => {
                if run.drawn >= run.frames {
                    self.keep_section();
                    wait_for_graphics_card(false);
                    scroll_view.need_layout();
                    return None;
                }
                let draw = if run.composes {
                    let travelled = COMPOSE_WIDTHS_A_SECOND * run.started.elapsed().as_secs_f64();
                    TestDraw::Compose {
                        shift: back_and_forth(travelled, 2.0) - 1.0,
                    }
                } else {
                    TestDraw::Redraw {
                        kept_frame: run.drawn as usize,
                    }
                };
                run.drawn += 1;
                request(draw);
                scroll_view.need_layout();
                Some(Active::Draws(run))
            }
        }
    }

    fn go_on_panning(&mut self, mut run: PanRun, scroll_view: &HostScrollView) -> Option<Active> {
        let now = Instant::now();
        let Some(lifted) = run.lifted else {
            let along = (run.started.elapsed().as_secs_f64() / PAN_SECONDS).min(1.0);
            let x = (run.to_x - run.from_x).mul_add(along, run.from_x);
            note_cause("driven finger");
            scroll_view.send_pointer_for_measuring(finger(PointerPhase::Move, x, run.y));
            if along >= 1.0 {
                note_cause("driven finger lifted");
                scroll_view.send_pointer_for_measuring(finger(PointerPhase::Up, x, run.y));
                self.keep_section();
                begin_section(&format!(
                    "settling on {} after the pan fed by {}",
                    run.to.words(),
                    run.rates.words()
                ));
                run.lifted = Some(now);
                run.frames_seen = 0;
                run.last_frame = now;
            }
            return Some(Active::Pan(run));
        };
        let frames = frames_in_section();
        if frames != run.frames_seen {
            run.frames_seen = frames;
            run.last_frame = now;
        }
        if now.duration_since(run.last_frame) < SETTLED_AFTER
            && now.duration_since(lifted) < LONGEST_SETTLING
        {
            return Some(Active::Pan(run));
        }
        self.keep_section();
        #[expect(clippy::cast_precision_loss, reason = "a handful of scroll views")]
        self.numbers.push((
            format!(
                "child scroll views after settling on {} (section {})",
                run.to.words(),
                self.sections.len()
            ),
            scroll_view.child_offsets().len() as f64,
        ));
        None
    }
}

struct Views {
    screen: Retained<UIView>,
    words: Retained<UILabel>,
    done: Retained<UIButton>,
}

/// What the measuring controller holds.
pub struct ControllerIvars {
    scroll_view: Weak<HostScrollView>,
    views: Views,
    state: RefCell<State>,
    link: RefCell<Option<Retained<CADisplayLink>>>,
    link_rates: Cell<Option<LinkRates>>,
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "HostMeasuringController"]
    #[ivars = ControllerIvars]
    struct MeasuringController;

    impl MeasuringController {
        #[unsafe(method(runItself:))]
        fn run_itself(&self, _sender: Option<&AnyObject>) {
            self.begin(Pass::Itself);
        }

        #[unsafe(method(runByHand:))]
        fn run_by_hand(&self, _sender: Option<&AnyObject>) {
            self.begin(Pass::ByHand);
        }

        #[unsafe(method(done:))]
        fn done(&self, _sender: Option<&AnyObject>) {
            self.ivars().state.borrow_mut().keep_section();
            self.finish();
        }

        #[unsafe(method(copyNumbers:))]
        fn copy_numbers(&self, _sender: Option<&AnyObject>) {
            let whole = self.ivars().state.borrow().whole.clone();
            let Some(whole) = whole else {
                return;
            };
            // SAFETY: `setString:` takes a string or nil, and is given a string.
            unsafe { UIPasteboard::generalPasteboard().setString(Some(&NSString::from_str(&whole))) };
            let words = format!("Copied {} bytes of numbers.\n{}", whole.len(), self.words());
            self.say(&words);
        }

        #[unsafe(method(sendAgain:))]
        fn send_again(&self, _sender: Option<&AnyObject>) {
            let mut state = self.ivars().state.borrow_mut();
            if state.whole.is_some() {
                state.post_whole();
            }
            drop(state);
            self.say(&self.words());
        }

        #[unsafe(method(tick:))]
        fn tick(&self, link: &CADisplayLink) {
            note_tick(link.timestamp(), link.targetTimestamp());
            self.refresh();
        }

        #[unsafe(method(poll:))]
        fn poll(&self, _timer: &NSTimer) {
            let mut state = self.ivars().state.borrow_mut();
            let any = state.take_results();
            let shows_screen = state.pass.is_none();
            let starts = shows_screen
                && state.options.starts_itself
                && state.launched.elapsed() >= STARTS_ITSELF_AFTER;
            if starts {
                state.options.starts_itself = false;
            }
            drop(state);
            if starts {
                self.begin(Pass::Itself);
            } else if any && shows_screen {
                self.say(&self.words());
            }
        }
    }

    unsafe impl NSObjectProtocol for MeasuringController {}
);

impl MeasuringController {
    fn words(&self) -> String {
        self.ivars().state.borrow().words()
    }

    fn say(&self, words: &str) {
        self.ivars()
            .views
            .words
            .setText(Some(&NSString::from_str(words)));
    }

    fn begin(&self, pass: Pass) {
        let Some(scroll_view) = self.ivars().scroll_view.load() else {
            return;
        };
        self.ivars().state.borrow_mut().begin(pass);
        UIApplication::sharedApplication(self.mtm()).setIdleTimerDisabled(true);
        self.ivars().views.screen.setHidden(true);
        scroll_view.need_layout();
        match pass {
            Pass::Itself => self.use_link(Some(LinkRates::Plain)),
            Pass::ByHand => {
                self.ivars().views.done.setHidden(false);
                begin_section("by hand");
            }
        }
    }

    fn refresh(&self) {
        let Some(scroll_view) = self.ivars().scroll_view.load() else {
            return;
        };
        let mut state = self.ivars().state.borrow_mut();
        if state.pass != Some(Pass::Itself) {
            return;
        }
        let goes_on = state.refresh(&scroll_view);
        let rates = state.rates;
        drop(state);
        if goes_on {
            self.use_link(Some(rates));
        } else {
            self.finish();
        }
    }

    fn finish(&self) {
        self.use_link(None);
        let mut state = self.ivars().state.borrow_mut();
        state.post_whole();
        state.pass = None;
        drop(state);
        UIApplication::sharedApplication(self.mtm()).setIdleTimerDisabled(false);
        self.ivars().views.done.setHidden(true);
        self.ivars().views.screen.setHidden(false);
        self.say(&self.words());
    }

    fn use_link(&self, rates: Option<LinkRates>) {
        if self.ivars().link_rates.get() == rates {
            return;
        }
        if let Some(link) = self.ivars().link.take() {
            link.invalidate();
        }
        self.ivars().link_rates.set(rates);
        let target: &AnyObject = self.as_ref();
        let link = match rates {
            None => return,
            // SAFETY: the controller defines `tick:` taking the display link as its one argument.
            Some(LinkRates::Moving) => unsafe { moving_display_link(target, sel!(tick:)) },
            Some(LinkRates::Plain) => {
                // SAFETY: the controller defines `tick:` taking the display link as its one argument.
                let link =
                    unsafe { CADisplayLink::displayLinkWithTarget_selector(target, sel!(tick:)) };
                // SAFETY: `NSRunLoopCommonModes` is a constant string that Foundation defines and never frees, and
                // the link is added to the main run loop, on whose thread it then calls the controller.
                unsafe {
                    link.addToRunLoop_forMode(&NSRunLoop::mainRunLoop(), NSRunLoopCommonModes)
                };
                link
            }
        };
        self.ivars().link.replace(Some(link));
    }
}

fn button(
    mtm: MainThreadMarker,
    title: &str,
    frame: CGRect,
    target: &MeasuringController,
    action: Sel,
) -> Retained<UIButton> {
    let button = UIButton::buttonWithType(UIButtonType::System, mtm);
    button.setTitle_forState(Some(&NSString::from_str(title)), UIControlState::Normal);
    button.setFrame(frame);
    button.setBackgroundColor(Some(&UIColor::systemGray5Color()));
    let target: &AnyObject = target.as_ref();
    // SAFETY: the controller defines each action given here, taking the sender as its one argument, and outlives
    // the button: it is kept until the process ends.
    unsafe {
        button.addTarget_action_forControlEvents(
            Some(target),
            action,
            UIControlEvents::TouchUpInside,
        );
    };
    button
}

fn low_power_and_heat() -> (bool, isize) {
    let Some(class) = AnyClass::get(c"NSProcessInfo") else {
        return (false, -1);
    };
    // SAFETY: `+[NSProcessInfo processInfo]` takes no arguments and returns the process's information, an object.
    let info: Option<Retained<AnyObject>> = unsafe { msg_send![class, processInfo] };
    let Some(info) = info else {
        return (false, -1);
    };
    // SAFETY: `isLowPowerModeEnabled` takes no arguments and returns a `BOOL`.
    let low_power: bool = unsafe { msg_send![&*info, isLowPowerModeEnabled] };
    // SAFETY: `thermalState` takes no arguments and returns an `NSInteger`.
    let heat: isize = unsafe { msg_send![&*info, thermalState] };
    (low_power, heat)
}

/// Lays the measuring screen over the app in `root`, when [`configure`](super::configure) turned measuring on, and
/// keeps its controller until the process ends.
pub fn show_screen(mtm: MainThreadMarker, root: &UIView, scroll_view: &HostScrollView) {
    let Some(options) = options() else {
        return;
    };
    let bounds = root.bounds();
    let width = bounds.size.width;
    let filling = UIViewAutoresizing::FlexibleWidth | UIViewAutoresizing::FlexibleHeight;
    let screen = UIView::initWithFrame(UIView::alloc(mtm), bounds);
    screen.setBackgroundColor(Some(&UIColor::systemBackgroundColor()));
    screen.setAutoresizingMask(filling);
    let words_height = (bounds.size.height - 60.0 - 4.0 * 54.0 - 40.0).max(120.0);
    let words = UILabel::initWithFrame(
        UILabel::alloc(mtm),
        CGRect::new(
            CGPoint::new(16.0, 60.0),
            CGSize::new(width - 32.0, words_height),
        ),
    );
    words.setNumberOfLines(0);
    words.setTextAlignment(NSTextAlignment::Left);
    // SAFETY: `setFont:` is given a font, never nil.
    unsafe { words.setFont(Some(&UIFont::systemFontOfSize(12.0))) };
    screen.addSubview(&words);

    let mut state = State::new(options);
    let (low_power, heat) = low_power_and_heat();
    state.device = format!(
        "{},\"low_power_mode\":{low_power},\"thermal_state\":{heat}}}",
        state.device.trim_end_matches('}')
    );
    let done_frame = CGRect::new(CGPoint::new(width - 84.0, 52.0), CGSize::new(72.0, 34.0));
    let placeholder = UIButton::buttonWithType(UIButtonType::System, mtm);
    let controller = MeasuringController::alloc(mtm).set_ivars(ControllerIvars {
        scroll_view: Weak::from(scroll_view),
        views: Views {
            screen: screen.clone(),
            words: words.clone(),
            done: placeholder.clone(),
        },
        state: RefCell::new(state),
        link: RefCell::new(None),
        link_rates: Cell::new(None),
    });
    // SAFETY: `init` is NSObject's initialiser, which takes no arguments.
    let controller: Retained<MeasuringController> = unsafe { msg_send![super(controller), init] };

    let done = placeholder;
    done.setTitle_forState(Some(&NSString::from_str("Done")), UIControlState::Normal);
    done.setFrame(done_frame);
    done.setBackgroundColor(Some(&UIColor::systemGray5Color()));
    done.setHidden(true);
    let target: &AnyObject = controller.as_ref();
    // SAFETY: the controller defines `done:` taking the sender as its one argument, and is kept until the process
    // ends.
    unsafe {
        done.addTarget_action_forControlEvents(
            Some(target),
            sel!(done:),
            UIControlEvents::TouchUpInside,
        );
    };

    let actions = [
        ("Run by itself", sel!(runItself:)),
        ("Run by hand", sel!(runByHand:)),
        ("Copy the numbers", sel!(copyNumbers:)),
        ("Send again", sel!(sendAgain:)),
    ];
    let mut top = 60.0 + words_height + 8.0;
    for (title, action) in actions {
        let frame = CGRect::new(CGPoint::new(16.0, top), CGSize::new(width - 32.0, 46.0));
        screen.addSubview(&button(mtm, title, frame, &controller, action));
        top += 54.0;
    }
    root.addSubview(&screen);
    root.addSubview(&done);
    controller.say(&controller.words());

    let target: &AnyObject = controller.as_ref();
    // SAFETY: the controller defines `poll:` taking the timer as its one argument; the timer holds it until the
    // process ends, and carries no user information.
    let _timer = unsafe {
        NSTimer::scheduledTimerWithTimeInterval_target_selector_userInfo_repeats(
            POLL_SECONDS,
            target,
            sel!(poll:),
            None,
            true,
        )
    };
    CONTROLLER.with_borrow_mut(|slot| *slot = Some(controller));
}
