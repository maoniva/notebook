//! The passes of the measuring build: what is recorded and posted, and the steps of the pass that drives itself.

use std::collections::VecDeque;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use drawing_vello::measuring::wait_for_graphics_card;
use geometry::Point;
use host_contract::{Modifiers, PointerButton, PointerEvent, PointerId, PointerKind, PointerPhase};
use objc2::Message;
use objc2::rc::Retained;
use objc2_core_foundation::CGPoint;
use objc2_ui_kit::UIScrollView;

use super::super::MeasuringOptions;
use super::super::device::{device_json, footprint_megabytes, low_power_and_heat};
use super::super::plan::{
    HandStep, LinkRates, Part, Step, TestMode, self_driving_steps, sliding_shift,
};
use super::super::posting::post_json;
use super::super::records::{
    Section, begin_section, end_section, fill_graphics_card_times, frames_in_section, json_of_post,
    json_string, note_cause, text_of_summaries,
};
use crate::frame_drawing::measured::{
    TestDraw, drop_textures, is_ready_for, keep_frame, kept_frame_glyph_counts, request,
    take_why_not_drawn, texture_count,
};
use crate::scroll_view::HostScrollView;

const PAN_SECONDS: f64 = 0.6;
const SETTLED_AFTER: Duration = Duration::from_millis(400);
const LONGEST_SETTLING: Duration = Duration::from_secs(3);
const SCROLL_REFRESHES: u32 = 300;
const LONGEST_SCROLL_REACH: f64 = 6000.0;
const SHORT_PAN_FRACTION: f64 = 0.5;
const FINGER: PointerId = PointerId(7);
const LOW_POWER_WORDS: &str = "LOW POWER MODE IS ON. Turn it off in Settings, Battery, before a run, for numbers \
    that compare. A run works either way and records which it was.\n\n";
const BY_HAND_WORDS: &str = "Run by hand: four steps, each named at the top of the screen. Do what it says, then \
    press Next at the top right, and Done after the last.";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Pass {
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
    reach: f64,
    direction: f64,
    travelled_to: f64,
    points_per_second: f64,
    started: Instant,
    refreshes: u32,
}

struct DrawRun {
    mode: TestMode,
    frames: u32,
    drawn: u32,
    started: Instant,
    failed: bool,
}

enum Active {
    Rest(Instant),
    Pan(PanRun),
    Scroll(ScrollRun),
    Draws(DrawRun),
}

/// What a pass has recorded and posted so far, and where the pass that drives itself is in its steps.
pub(super) struct State {
    pub(super) options: MeasuringOptions,
    device_at_launch: String,
    device: String,
    shortest_refresh_ms: f64,
    pub(super) launched: Instant,
    run: String,
    pub(super) pass: Option<Pass>,
    hand_step: usize,
    steps: VecDeque<Step>,
    active: Option<Active>,
    pub(super) rates: LinkRates,
    sections: Vec<Section>,
    sections_posted: usize,
    parts_posted: usize,
    numbers: Vec<(String, f64)>,
    problems: Vec<String>,
    results: Receiver<(String, Result<String, String>)>,
    sender: Sender<(String, Result<String, String>)>,
    pub(super) whole: Option<String>,
    whole_sent: Option<Result<String, String>>,
    said: Vec<String>,
    banner: Option<String>,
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

fn device_with_power(device_at_launch: &str) -> (String, bool, isize) {
    let (low_power, heat) = low_power_and_heat();
    let device = format!(
        "{},\"low_power_mode\":{low_power},\"thermal_state\":{heat}}}",
        device_at_launch.trim_end_matches('}')
    );
    (device, low_power, heat)
}

impl State {
    pub(super) fn new(options: MeasuringOptions) -> Self {
        let (device_at_launch, shortest_refresh_ms) = device_json();
        let (device, _, _) = device_with_power(&device_at_launch);
        let (sender, results) = channel();
        Self {
            options,
            device_at_launch,
            device,
            shortest_refresh_ms,
            launched: Instant::now(),
            run: String::new(),
            pass: None,
            hand_step: 0,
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
            banner: None,
        }
    }

    pub(super) fn begin(&mut self, pass: Pass) {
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
        self.hand_step = 0;
        let (device, low_power, heat) = device_with_power(&self.device_at_launch);
        self.device = device;
        self.numbers.push((
            "low power mode at the start of the pass, 1 when on".to_owned(),
            f64::from(u8::from(low_power)),
        ));
        #[expect(clippy::cast_precision_loss, reason = "a thermal state is 0 to 3")]
        self.numbers.push((
            "thermal state at the start of the pass, 0 nominal to 3 critical".to_owned(),
            heat as f64,
        ));
        match pass {
            Pass::Itself => {
                self.steps = self_driving_steps().into();
                self.banner = None;
            }
            Pass::ByHand => {
                self.steps = VecDeque::new();
                self.begin_hand_step();
            }
        }
    }

    fn begin_hand_step(&mut self) {
        let step = HandStep::ALL[self.hand_step.min(HandStep::ALL.len() - 1)];
        begin_section(step.label());
        self.banner = Some(format!(
            "Step {} of {}. {} Then press {}.",
            self.hand_step + 1,
            HandStep::ALL.len(),
            step.asks(),
            self.next_button_title()
        ));
    }

    /// What the button that ends a step of the pass by hand says.
    pub(super) const fn next_button_title(&self) -> &'static str {
        if self.hand_step + 1 < HandStep::ALL.len() {
            "Next"
        } else {
            "Done"
        }
    }

    /// Ends the step of the pass by hand that records, begins the next, and says whether there was a next.
    pub(super) fn next_hand_step(&mut self) -> bool {
        self.keep_section();
        self.hand_step += 1;
        if self.hand_step < HandStep::ALL.len() {
            self.begin_hand_step();
            true
        } else {
            self.banner = None;
            false
        }
    }

    /// What the screen shows over the app while a pass runs, or `None` for nothing.
    pub(super) fn banner(&self) -> Option<&str> {
        self.banner.as_deref()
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
        fill_graphics_card_times(&mut self.sections);
        self.parts_posted += 1;
        let post = format!("part-{:02}", self.parts_posted);
        let json = self.json_of(&post, &self.sections[self.sections_posted..]);
        self.sections_posted = self.sections.len();
        let pass = self.pass.map_or("none", Pass::words);
        self.send(format!("{}-{pass}-{post}", self.run), json);
    }

    pub(super) fn post_whole(&mut self) {
        fill_graphics_card_times(&mut self.sections);
        let json = self.json_of("whole", &self.sections);
        let pass = self.pass.map_or("none", Pass::words);
        self.send(format!("{}-{pass}-whole", self.run), json.clone());
        self.whole = Some(json);
        self.whole_sent = None;
    }

    pub(super) fn keep_section(&mut self) {
        if let Some(section) = end_section() {
            self.sections.push(section);
        }
    }

    pub(super) fn take_results(&mut self) -> bool {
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

    pub(super) fn words(&self) -> String {
        let low_power = if low_power_and_heat().0 {
            LOW_POWER_WORDS
        } else {
            ""
        };
        let Some(whole) = self.whole.as_ref() else {
            return format!(
                "{low_power}Notebook measuring build\n{}\nThe numbers go to {} on the tailnet.\n\nRun by itself: \
                 about three minutes, with no touch. Leave the phone awake and still until this screen comes \
                 back. Its last minute shows test modes, each named at the top of the screen: one part at a \
                 time, or the three parts sliding side by side.\n\n{}",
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
        let mut words = format!("{low_power}{sent}\n{} bytes of numbers.\n", whole.len());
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
    pub(super) fn refresh(&mut self, scroll_view: &HostScrollView) -> bool {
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

    fn note_footprint(&mut self, label: &str) {
        match footprint_megabytes() {
            Some(megabytes) => self
                .numbers
                .push((format!("footprint in megabytes, {label}"), megabytes)),
            None => self
                .problems
                .push(format!("No footprint was given {label}.")),
        }
    }

    fn rest_until_fed_by(&mut self, rates: LinkRates, step: Step) -> Option<Active> {
        if self.rates == rates {
            return None;
        }
        self.rates = rates;
        self.steps.push_front(step);
        Some(Active::Rest(Instant::now() + Duration::from_millis(300)))
    }

    fn start(&mut self, step: Step, scroll_view: &HostScrollView) -> Option<Active> {
        match step {
            Step::Rest(seconds) => Some(Active::Rest(
                Instant::now() + Duration::from_secs_f64(seconds),
            )),
            Step::Footprint(label) => {
                self.note_footprint(label);
                None
            }
            Step::Pan { rates, .. } => self
                .rest_until_fed_by(rates, step)
                .or_else(|| self.start_pan(step, scroll_view)),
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
                self.rest_until_fed_by(LinkRates::Moving, step).or_else(|| {
                    let view: &UIScrollView = scroll_view;
                    Some(self.start_scroll(view.retain(), "the notebook view", points_per_second))
                })
            }
            Step::ScrollNoteList(points_per_second) => {
                let Some(view) = scroll_view.tallest_child_scroll_view() else {
                    self.problems
                        .push("No note list was found to scroll.".to_owned());
                    return None;
                };
                Some(self.start_scroll(view, "the note list", points_per_second))
            }
            Step::Draw {
                mode,
                frames,
                waits_for_graphics_card,
            } => self.start_draws(mode, frames, waits_for_graphics_card),
            Step::PostSoFar => {
                self.post_so_far();
                None
            }
            Step::DropTextures => {
                drop_textures();
                None
            }
            Step::DrawKeptTextures
            | Step::HoldTextures(_)
            | Step::DrawPlatformLayers
            | Step::DropPlatformLayers
            | Step::StartSkia
            | Step::EndSkia => {
                self.prepare(step, scroll_view);
                None
            }
        }
    }

    fn start_pan(&mut self, step: Step, scroll_view: &HostScrollView) -> Option<Active> {
        let Step::Pan {
            to,
            from_fraction,
            to_fraction,
            rates,
        } = step
        else {
            return None;
        };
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
        let short = if (to_fraction - from_fraction).abs() < SHORT_PAN_FRACTION {
            "short "
        } else {
            ""
        };
        begin_section(&format!(
            "{short}pan to {}, fed by {}",
            to.words(),
            rates.words()
        ));
        note_cause("driven finger");
        scroll_view.send_pointer_for_measuring(finger(PointerPhase::Down, run.from_x, run.y));
        Some(Active::Pan(run))
    }

    fn start_draws(
        &mut self,
        mode: TestMode,
        frames: u32,
        waits_for_graphics_card: bool,
    ) -> Option<Active> {
        if !is_ready_for(mode) {
            self.problems.push(format!(
                "Nothing was made to draw from for: {}.",
                mode.words()
            ));
            return None;
        }
        wait_for_graphics_card(waits_for_graphics_card);
        let waiting = if waits_for_graphics_card {
            ", waiting for the graphics card before presenting"
        } else {
            ""
        };
        let label = format!("{}{waiting}", mode.words());
        begin_section(&label);
        self.banner = Some(format!("TEST MODE, not the app. {label}"));
        Some(Active::Draws(DrawRun {
            mode,
            frames,
            drawn: 0,
            started: Instant::now(),
            failed: false,
        }))
    }

    fn prepare(&mut self, step: Step, scroll_view: &HostScrollView) {
        let started = Instant::now();
        let prepared = scroll_view
            .with_drawing_for_measuring(|drawing, size| match step {
                Step::DrawKeptTextures => drawing.keep_textures_of_kept_frames(size).map(|times| {
                    (1..)
                        .zip(times)
                        .map(|(place, spent)| {
                            (
                                format!("milliseconds to draw kept frame {place} into a texture"),
                                spent.as_secs_f64() * 1000.0,
                            )
                        })
                        .collect()
                }),
                Step::HoldTextures(count) => {
                    let held = drawing.hold_textures(count, size);
                    #[expect(clippy::cast_precision_loss, reason = "a handful of textures")]
                    let held_now = texture_count() as f64;
                    held.map(|()| {
                        vec![(
                            format!("textures held when {count} were asked for"),
                            held_now,
                        )]
                    })
                }
                Step::DrawPlatformLayers => drawing.draw_platform_layers(size).map(|count| {
                    #[expect(clippy::cast_precision_loss, reason = "a handful of layers")]
                    let count = count as f64;
                    vec![("platform layers made and drawn once".to_owned(), count)]
                }),
                Step::DropPlatformLayers => {
                    drawing.drop_platform_layers();
                    Ok(Vec::new())
                }
                Step::StartSkia => drawing.start_skia(size).map(|drawn| {
                    let mut numbers = Vec::new();
                    for ((place, drawn), in_frame) in
                        (1..).zip(drawn).zip(kept_frame_glyph_counts())
                    {
                        #[expect(
                            clippy::cast_precision_loss,
                            reason = "a count of glyphs or shapes"
                        )]
                        numbers.extend([
                            (format!("glyphs in kept frame {place}"), in_frame as f64),
                            (
                                format!("glyphs Skia drew of kept frame {place}"),
                                drawn.glyphs as f64,
                            ),
                            (
                                format!("glyphs Skia left out of kept frame {place}"),
                                drawn.glyphs_skipped as f64,
                            ),
                            (
                                format!("shapes Skia drew of kept frame {place}"),
                                drawn.shapes as f64,
                            ),
                        ]);
                    }
                    numbers
                }),
                Step::EndSkia => {
                    drawing.end_skia();
                    Ok(Vec::new())
                }
                _ => Ok(Vec::new()),
            })
            .unwrap_or_else(|| Err("the host was busy".to_owned()));
        match prepared {
            Ok(numbers) => self.numbers.extend(numbers),
            Err(why) => self.problems.push(format!("{step:?} failed: {why}.")),
        }
        if step == Step::StartSkia {
            self.numbers.push((
                "milliseconds for Skia to start and keep an image of each kept frame".to_owned(),
                started.elapsed().as_secs_f64() * 1000.0,
            ));
        }
        scroll_view.need_layout();
    }

    fn start_scroll(
        &mut self,
        view: Retained<UIScrollView>,
        what: &str,
        points_per_second: f64,
    ) -> Active {
        let at = view.contentOffset().y;
        let last = (view.contentSize().height - view.bounds().size.height).max(0.0);
        let (below, above) = ((last - at).max(0.0), at.max(0.0));
        let (reach, direction) = if below >= above {
            (below.min(LONGEST_SCROLL_REACH), 1.0)
        } else {
            (above.min(LONGEST_SCROLL_REACH), -1.0)
        };
        self.numbers.push((
            format!(
                "points {what} can scroll {} in its measured run at {points_per_second:.0} points a second",
                if direction > 0.0 { "down" } else { "up" }
            ),
            reach,
        ));
        begin_section(&format!(
            "scrolling {what} at {points_per_second:.0} points a second, fed by {}",
            self.rates.words()
        ));
        Active::Scroll(ScrollRun {
            view,
            reach,
            direction,
            travelled_to: 0.0,
            points_per_second,
            started: Instant::now(),
            refreshes: 0,
        })
    }

    fn go_on(&mut self, active: Active, scroll_view: &HostScrollView) -> Option<Active> {
        match active {
            Active::Rest(until) => (Instant::now() < until).then_some(Active::Rest(until)),
            Active::Pan(run) => self.go_on_panning(run, scroll_view),
            Active::Scroll(run) => self.go_on_scrolling(run),
            Active::Draws(run) => self.go_on_drawing(run, scroll_view),
        }
    }

    /// Moves the scroll view by how far the run has travelled since the last refresh, from wherever the app has
    /// put it since, so that an offset the app corrects as it lays out notes is not fought.
    fn go_on_scrolling(&mut self, mut run: ScrollRun) -> Option<Active> {
        run.refreshes += 1;
        let ends = run.refreshes >= SCROLL_REFRESHES;
        let travelled = run.points_per_second * run.started.elapsed().as_secs_f64();
        let travel_to = if ends {
            0.0
        } else {
            back_and_forth(travelled, run.reach)
        };
        let at = run.view.contentOffset();
        let last = (run.view.contentSize().height - run.view.bounds().size.height).max(0.0);
        let y = run
            .direction
            .mul_add(travel_to - run.travelled_to, at.y)
            .clamp(0.0, last);
        run.travelled_to = travel_to;
        note_cause("driven scroll");
        run.view.setContentOffset(CGPoint::new(at.x, y));
        if !ends {
            return Some(Active::Scroll(run));
        }
        self.keep_section();
        None
    }

    fn go_on_drawing(&mut self, mut run: DrawRun, scroll_view: &HostScrollView) -> Option<Active> {
        if let Some(why) = take_why_not_drawn()
            && !run.failed
        {
            run.failed = true;
            self.problems.push(format!(
                "A frame of \"{}\" was not drawn: {why}.",
                run.mode.words()
            ));
        }
        if run.drawn >= run.frames {
            self.keep_section();
            wait_for_graphics_card(false);
            self.banner = None;
            scroll_view.need_layout();
            return None;
        }
        let shift = if run.mode.slides() {
            sliding_shift(run.started.elapsed().as_secs_f64())
        } else {
            0.0
        };
        request(TestDraw {
            mode: run.mode,
            frame: run.drawn,
            shift,
        });
        run.drawn += 1;
        scroll_view.need_layout();
        Some(Active::Draws(run))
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
                let short = if (run.to_x - run.from_x).abs()
                    < SHORT_PAN_FRACTION * scroll_view.bounds().size.width
                {
                    "short "
                } else {
                    ""
                };
                begin_section(&format!(
                    "settling on {} after the {short}pan fed by {}",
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
