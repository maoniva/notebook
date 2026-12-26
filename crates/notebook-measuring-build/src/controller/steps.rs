use std::time::{Duration, Instant};

use geometry::{Point, pixels_from_f64};
use host_apple::Utf16Range;
use host_contract::{
    Frame, Modifiers, PointerButton, PointerEvent, PointerId, PointerKind, PointerPhase,
};
use objc2::rc::Retained;
use objc2_core_foundation::{CGPoint, CGSize};
use objc2_ui_kit::{UIScrollView, UIView};

use super::super::plan::{
    LinkRates, Part, REDRAW_WORDS, Step, TypedKey, back_and_forth, kept_frame_shown, typed_keys,
};
use super::super::records::SectionKind;
use super::super::summary::count_as_number;
use super::pass::State;
use host_ios::AppScene;

const PAN_SECONDS: f64 = 0.6;
const SETTLED_AFTER: Duration = Duration::from_millis(400);
const LONGEST_SETTLING: Duration = Duration::from_secs(3);
const SCROLL_REFRESHES: u32 = 300;
const LONGEST_SCROLL_REACH: f64 = 6000.0;
const SHORT_PAN_FRACTION: f64 = 0.5;
const REFRESHES_A_KEY: u32 = 4;
const LINK_CHANGE_REST: Duration = Duration::from_millis(300);
const FINGER: PointerId = PointerId(7);

pub(super) struct PanRun {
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

pub(super) struct ScrollRun {
    view: Retained<UIScrollView>,
    reach: f64,
    direction: f64,
    travelled_to: f64,
    points_per_second: f64,
    started: Instant,
    refreshes: u32,
}

pub(super) struct DrawRun {
    frames: u32,
    drawn: u32,
}

pub(super) struct TurningShapeRun {
    still: Frame,
    frames: u32,
    drawn: u32,
}

pub(super) struct TypingRun {
    keys: Vec<TypedKey>,
    pressed: usize,
    refreshes: u32,
}

pub(super) enum Active {
    Rest(Instant),
    Pan(PanRun),
    Scroll(ScrollRun),
    Draws(DrawRun),
    Typing(TypingRun),
    TurningShape(TurningShapeRun),
}

fn finger(phase: PointerPhase, x: f64, y: f64) -> PointerEvent {
    PointerEvent {
        pointer: FINGER,
        kind: PointerKind::Finger,
        phase,
        position: Point::new(pixels_from_f64(x), pixels_from_f64(y)),
        button: matches!(phase, PointerPhase::Down | PointerPhase::Up)
            .then_some(PointerButton::Primary),
        modifiers: Modifiers::NONE,
    }
}

const fn short_words(short: bool) -> &'static str {
    if short { "short " } else { "" }
}

impl State {
    pub(super) fn refresh(&mut self, scene: &AppScene) -> bool {
        if let Some(active) = self.active.take() {
            self.active = self.go_on(active, scene);
            return true;
        }
        while let Some(step) = self.steps.pop_front() {
            self.active = self.start(step, scene);
            if self.active.is_some() {
                return true;
            }
        }
        false
    }

    fn rest_until_fed_by(&mut self, rates: LinkRates, step: Step) -> Option<Active> {
        if self.rates == rates {
            return None;
        }
        self.rates = rates;
        self.steps.push_front(step);
        Some(Active::Rest(Instant::now() + LINK_CHANGE_REST))
    }

    fn start(&mut self, step: Step, scene: &AppScene) -> Option<Active> {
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
                .or_else(|| self.start_pan(step, scene)),
            Step::KeepFrame(part) => {
                match scene.frame_on_screen() {
                    Some(frame) => self.kept_frames.push(frame),
                    None => self.problems.push(format!(
                        "No frame was on screen to keep as {}.",
                        part.words()
                    )),
                }
                None
            }
            Step::ScrollNotebookView(points_per_second) => {
                self.rest_until_fed_by(LinkRates::Moving, step).or_else(|| {
                    let Some(view) = scene.scroll_view() else {
                        self.problems
                            .push("No notebook view was found to scroll.".to_owned());
                        return None;
                    };
                    Some(self.start_scroll(view, "the notebook view", points_per_second))
                })
            }
            Step::ScrollNoteList(points_per_second) => {
                let Some(view) = note_list(scene) else {
                    self.problems
                        .push("No note list was found to scroll.".to_owned());
                    return None;
                };
                Some(self.start_scroll(view, "the note list", points_per_second))
            }
            Step::PlaceCaret => {
                self.place_caret(scene);
                None
            }
            Step::Type(line) => Some(self.start_typing(line)),
            Step::PutKeyboardAway => {
                scene.unfocus();
                None
            }
            Step::TapCaretInPlace => {
                self.records.note_cause("driven tap on the caret");
                scene.tap_caret_in_place();
                None
            }
            Step::TurnShape(frames) => self.start_turning_shape(frames, scene),
            Step::BeginLayerScenario { name, kind } => {
                self.records.begin_section(name, kind);
                self.one_section_for_every_step = true;
                None
            }
            Step::EndLayerScenario => {
                self.one_section_for_every_step = false;
                self.records.keep_section();
                None
            }
            Step::Redraw(frames) => self.start_redraw(frames),
            Step::PostSoFar => {
                self.post_so_far(scene);
                None
            }
        }
    }

    fn start_redraw(&mut self, frames: u32) -> Option<Active> {
        if self.kept_frames.is_empty() {
            self.problems.push(format!(
                "No frame was kept to draw from for: {REDRAW_WORDS}."
            ));
            return None;
        }
        self.records.take_frames_not_presented();
        self.begin_step_section(REDRAW_WORDS, SectionKind::TestDraw);
        self.set_banner(Some(format!("TEST MODE, not the app. {REDRAW_WORDS}")));
        Some(Active::Draws(DrawRun { frames, drawn: 0 }))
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
        self.begin_step_section(
            &format!(
                "scrolling {what} at {points_per_second:.0} points a second, fed by {}",
                self.rates.words()
            ),
            SectionKind::App,
        );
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

    fn start_turning_shape(&mut self, frames: u32, scene: &AppScene) -> Option<Active> {
        let Some(still) = scene.frame_on_screen() else {
            self.problems
                .push("No frame was on screen for the shape to turn over.".to_owned());
            return None;
        };
        Some(Active::TurningShape(TurningShapeRun {
            still,
            frames,
            drawn: 0,
        }))
    }

    fn place_caret(&mut self, scene: &AppScene) {
        scene.focus();
        let caret = scene
            .scroll_view()
            .map(|view| caret_point_in_middle(&view))
            .and_then(|point| scene.units_at_screen_point(point));
        match caret {
            Some(units) => scene.select(Utf16Range {
                start: units,
                end: units,
            }),
            None => self
                .problems
                .push("No place for the caret was found to type at.".to_owned()),
        }
    }

    fn start_typing(&self, line: &'static str) -> Active {
        self.begin_step_section(
            &format!("typing a key every {REFRESHES_A_KEY} refreshes, then deleting each"),
            SectionKind::App,
        );
        Active::Typing(TypingRun {
            keys: typed_keys(line),
            pressed: 0,
            refreshes: 0,
        })
    }

    fn go_on(&mut self, active: Active, scene: &AppScene) -> Option<Active> {
        match active {
            Active::Rest(until) => (Instant::now() < until).then_some(Active::Rest(until)),
            Active::Pan(run) => self.go_on_panning(run, scene),
            Active::Scroll(run) => self.go_on_scrolling(run),
            Active::Draws(run) => self.go_on_drawing(run, scene),
            Active::Typing(run) => self.go_on_typing(run, scene),
            Active::TurningShape(run) => self.go_on_turning_shape(run, scene),
        }
    }

    fn go_on_turning_shape(
        &mut self,
        mut run: TurningShapeRun,
        scene: &AppScene,
    ) -> Option<Active> {
        if run.drawn >= run.frames {
            scene.ask_for_layout_pass();
            return None;
        }
        let turned = self
            .turning_shape
            .as_mut()
            .map(|turning_shape| turning_shape(&run.still))?;
        match turned {
            Ok(frame) => self.records.draw_in_place_of_app(frame),
            Err(why) => {
                self.problems
                    .push(format!("The shape stopped turning: {why}."));
                return None;
            }
        }
        run.drawn += 1;
        scene.ask_for_layout_pass();
        Some(Active::TurningShape(run))
    }

    fn go_on_typing(&mut self, mut run: TypingRun, scene: &AppScene) -> Option<Active> {
        run.refreshes += 1;
        if !run.refreshes.is_multiple_of(REFRESHES_A_KEY) {
            return Some(Active::Typing(run));
        }
        let Some(key) = run.keys.get(run.pressed).copied() else {
            self.keep_step_section();
            return None;
        };
        self.records.note_cause("driven key");
        let taken = match key {
            TypedKey::Letter(letter) => scene.insert_text(&letter.to_string()),
            TypedKey::DeleteBackward => scene.delete_backward(),
        };
        if !taken {
            self.problems.push(format!(
                "The text input view went away after {} of {} keys; the typing section ends there.",
                run.pressed,
                run.keys.len()
            ));
            self.keep_step_section();
            return None;
        }
        run.pressed += 1;
        Some(Active::Typing(run))
    }

    fn go_on_scrolling(&self, mut run: ScrollRun) -> Option<Active> {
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
        self.records.note_cause("driven scroll");
        run.view.setContentOffset(CGPoint::new(at.x, y));
        if !ends {
            return Some(Active::Scroll(run));
        }
        self.keep_step_section();
        None
    }

    fn go_on_drawing(&mut self, mut run: DrawRun, scene: &AppScene) -> Option<Active> {
        if run.drawn >= run.frames {
            self.keep_step_section();
            let not_presented = self.records.take_frames_not_presented();
            if not_presented > 0 {
                self.problems.push(format!(
                    "{not_presented} of {} frames of \"{REDRAW_WORDS}\" were drawn and not presented.",
                    run.frames
                ));
            }
            self.set_banner(None);
            scene.ask_for_layout_pass();
            return None;
        }
        let shown = kept_frame_shown(run.drawn, self.kept_frames.len());
        if let Some(frame) = self.kept_frames.get(shown) {
            self.records.draw_in_place_of_app(frame.clone());
        }
        run.drawn += 1;
        scene.ask_for_layout_pass();
        Some(Active::Draws(run))
    }

    fn lift_finger(&mut self, run: &mut PanRun, x: f64, scene: &AppScene) {
        self.records.note_cause("driven finger lifted");
        self.send_finger(scene, finger(PointerPhase::Up, x, run.y));
        self.keep_step_section();
        let short = (run.to_x - run.from_x).abs() < SHORT_PAN_FRACTION * scene_size(scene).width;
        self.begin_step_section(
            &format!(
                "settling on {} after the {}pan fed by {}",
                run.to.words(),
                short_words(short),
                run.rates.words()
            ),
            SectionKind::App,
        );
        let now = Instant::now();
        run.lifted = Some(now);
        run.frames_seen = 0;
        run.last_frame = now;
    }

    fn go_on_panning(&mut self, mut run: PanRun, scene: &AppScene) -> Option<Active> {
        let now = Instant::now();
        let Some(lifted) = run.lifted else {
            let along = (run.started.elapsed().as_secs_f64() / PAN_SECONDS).min(1.0);
            let x = (run.to_x - run.from_x).mul_add(along, run.from_x);
            self.records.note_cause("driven finger");
            self.send_finger(scene, finger(PointerPhase::Move, x, run.y));
            if along >= 1.0 {
                self.lift_finger(&mut run, x, scene);
            }
            return Some(Active::Pan(run));
        };
        let frames = self.records.frames_in_section();
        if frames != run.frames_seen {
            run.frames_seen = frames;
            run.last_frame = now;
        }
        if now.duration_since(run.last_frame) < SETTLED_AFTER
            && now.duration_since(lifted) < LONGEST_SETTLING
        {
            return Some(Active::Pan(run));
        }
        self.keep_step_section();
        self.numbers.push((
            format!(
                "child scroll views after settling on {} (section {})",
                run.to.words(),
                self.records.sections_kept()
            ),
            count_as_number(scene.child_offsets().len()),
        ));
        None
    }
}

fn note_list(scene: &AppScene) -> Option<Retained<UIScrollView>> {
    scene
        .vertical_child_scroll_views()
        .into_iter()
        .max_by(|(_, one), (_, other)| one.total_cmp(other))
        .map(|(view, _)| view)
}

fn scene_size(scene: &AppScene) -> CGSize {
    scene
        .scroll_view()
        .map_or(CGSize::new(0.0, 0.0), |view| view.bounds().size)
}

fn caret_point_in_middle(view: &UIScrollView) -> CGPoint {
    let shown: &UIView = view;
    let bounds = shown.bounds();
    let middle = CGPoint::new(
        bounds.size.width.mul_add(0.5, bounds.origin.x),
        bounds.size.height.mul_add(0.4, bounds.origin.y),
    );
    shown.convertPoint_toView(middle, None)
}

impl State {
    fn send_finger(&mut self, scene: &AppScene, pointer: PointerEvent) {
        if scene.send_pointer(pointer).is_none() && !self.finger_refused {
            self.finger_refused = true;
            self.problems
                .push("The host was busy or gone when a driven finger was sent.".to_owned());
        }
    }

    fn start_pan(&mut self, step: Step, scene: &AppScene) -> Option<Active> {
        let Step::Pan {
            to,
            from_fraction,
            to_fraction,
            rates,
        } = step
        else {
            return None;
        };
        let size = scene_size(scene);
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
        let short = (to_fraction - from_fraction).abs() < SHORT_PAN_FRACTION;
        self.begin_step_section(
            &format!(
                "{}pan to {}, fed by {}",
                short_words(short),
                to.words(),
                rates.words()
            ),
            SectionKind::App,
        );
        self.records.note_cause("driven finger");
        self.send_finger(scene, finger(PointerPhase::Down, run.from_x, run.y));
        Some(Active::Pan(run))
    }
}
