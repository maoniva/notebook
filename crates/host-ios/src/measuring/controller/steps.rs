use std::time::{Duration, Instant};

use geometry::{Point, pixels_from_f64};
use host_contract::{Modifiers, PointerButton, PointerEvent, PointerId, PointerKind, PointerPhase};
use objc2::Message;
use objc2::rc::Retained;
use objc2_core_foundation::CGPoint;
use objc2_foundation::NSString;
use objc2_ui_kit::{UIKeyInput, UIResponder, UIScrollView, UITextInput, UIView};

use super::super::plan::{
    LinkRates, Part, Step, TestMode, TypedKey, back_and_forth, sliding_shift, typed_keys,
};
use super::super::records::{SectionKind, begin_section, frames_in_section, note_cause};
use super::super::summary::count_as_number;
use super::pass::State;
use crate::frame_drawing::FrameDrawing;
use crate::frame_drawing::measured::{
    TestDraw, drop_images, is_ready_for, keep_frame, request, take_why_not_drawn,
};
use crate::scroll_view::HostScrollView;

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
    mode: TestMode,
    frames: u32,
    drawn: u32,
    started: Instant,
    failed: bool,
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

    fn rest_until_fed_by(&mut self, rates: LinkRates, step: Step) -> Option<Active> {
        if self.rates == rates {
            return None;
        }
        self.rates = rates;
        self.steps.push_front(step);
        Some(Active::Rest(Instant::now() + LINK_CHANGE_REST))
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
                .or_else(|| start_pan(step, scroll_view)),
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
            Step::Type(line) => self.start_typing(line, scroll_view),
            Step::Draw { .. } => self.start_draws(step, scroll_view),
            Step::KeepImages => {
                self.keep_images(scroll_view);
                None
            }
            Step::DropImages => {
                drop_images();
                None
            }
            Step::PostSoFar => {
                self.post_so_far(scroll_view);
                None
            }
        }
    }

    fn start_draws(&mut self, step: Step, scroll_view: &HostScrollView) -> Option<Active> {
        let Step::Draw {
            mode,
            frames,
            waits_for_graphics_card,
        } = step
        else {
            return None;
        };
        if !is_ready_for(mode) {
            self.problems.push(format!(
                "Nothing was made to draw from for: {}.",
                mode.words()
            ));
            return None;
        }
        scroll_view.with_drawing_for_measuring(|drawing, _| {
            drawing.wait_for_the_graphics_card(waits_for_graphics_card);
        });
        let waiting = if waits_for_graphics_card {
            ", waiting for the graphics card before the next"
        } else {
            ""
        };
        let label = format!("{}{waiting}", mode.words());
        begin_section(&label, SectionKind::TestDraw);
        self.set_banner(Some(format!("TEST MODE, not the app. {label}")));
        Some(Active::Draws(DrawRun {
            mode,
            frames,
            drawn: 0,
            started: Instant::now(),
            failed: false,
        }))
    }

    fn keep_images(&mut self, scroll_view: &HostScrollView) {
        let kept = scroll_view
            .with_drawing_for_measuring(FrameDrawing::keep_images)
            .unwrap_or_else(|| Err(String::from("the host was busy")));
        match kept {
            Ok(times) => {
                for (place, spent) in (1..).zip(times) {
                    self.numbers.push((
                        format!("milliseconds for Skia to keep an image of kept frame {place}"),
                        spent.as_secs_f64() * 1000.0,
                    ));
                }
            }
            Err(why) => self.problems.push(format!("Skia kept no images: {why}.")),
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
        begin_section(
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

    fn start_typing(&mut self, line: &'static str, scroll_view: &HostScrollView) -> Option<Active> {
        let Some(view) = scroll_view.text_input_view() else {
            self.problems
                .push("No text input view was found to type into.".to_owned());
            return None;
        };
        let responder: &UIResponder = view.as_ref();
        responder.becomeFirstResponder();
        let shown: &UIView = scroll_view.as_ref();
        let bounds = shown.bounds();
        let middle = CGPoint::new(
            bounds.size.width.mul_add(0.5, bounds.origin.x),
            bounds.size.height.mul_add(0.4, bounds.origin.y),
        );
        let at = view.convertPoint_fromView(middle, Some(shown));
        let caret = view
            .closestPositionToPoint(at)
            .and_then(|place| view.textRangeFromPosition_toPosition(&place, &place));
        if caret.is_none() {
            self.problems
                .push("No place for the caret was found to type at.".to_owned());
        }
        view.setSelectedTextRange(caret.as_deref());
        begin_section(
            &format!("typing a key every {REFRESHES_A_KEY} refreshes, then deleting each"),
            SectionKind::App,
        );
        Some(Active::Typing(TypingRun {
            keys: typed_keys(line),
            pressed: 0,
            refreshes: 0,
        }))
    }

    fn go_on(&mut self, active: Active, scroll_view: &HostScrollView) -> Option<Active> {
        match active {
            Active::Rest(until) => (Instant::now() < until).then_some(Active::Rest(until)),
            Active::Pan(run) => self.go_on_panning(run, scroll_view),
            Active::Scroll(run) => self.go_on_scrolling(run),
            Active::Draws(run) => self.go_on_drawing(run, scroll_view),
            Active::Typing(run) => self.go_on_typing(run, scroll_view),
        }
    }

    fn go_on_typing(&mut self, mut run: TypingRun, scroll_view: &HostScrollView) -> Option<Active> {
        let view = scroll_view.text_input_view()?;
        run.refreshes += 1;
        if !run.refreshes.is_multiple_of(REFRESHES_A_KEY) {
            return Some(Active::Typing(run));
        }
        let Some(key) = run.keys.get(run.pressed).copied() else {
            self.keep_section();
            let responder: &UIResponder = view.as_ref();
            responder.resignFirstResponder();
            return None;
        };
        note_cause("driven key");
        match key {
            TypedKey::Letter(letter) => {
                view.insertText(&NSString::from_str(&letter.to_string()));
            }
            TypedKey::DeleteBackward => view.deleteBackward(),
        }
        run.pressed += 1;
        Some(Active::Typing(run))
    }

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
            scroll_view.with_drawing_for_measuring(|drawing, _| {
                drawing.wait_for_the_graphics_card(false);
            });
            self.set_banner(None);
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

    fn lift_finger(&mut self, run: &mut PanRun, x: f64, scroll_view: &HostScrollView) {
        note_cause("driven finger lifted");
        scroll_view.send_pointer_for_measuring(finger(PointerPhase::Up, x, run.y));
        self.keep_section();
        let short =
            (run.to_x - run.from_x).abs() < SHORT_PAN_FRACTION * scroll_view.bounds().size.width;
        begin_section(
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

    fn go_on_panning(&mut self, mut run: PanRun, scroll_view: &HostScrollView) -> Option<Active> {
        let now = Instant::now();
        let Some(lifted) = run.lifted else {
            let along = (run.started.elapsed().as_secs_f64() / PAN_SECONDS).min(1.0);
            let x = (run.to_x - run.from_x).mul_add(along, run.from_x);
            note_cause("driven finger");
            scroll_view.send_pointer_for_measuring(finger(PointerPhase::Move, x, run.y));
            if along >= 1.0 {
                self.lift_finger(&mut run, x, scroll_view);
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
        self.numbers.push((
            format!(
                "child scroll views after settling on {} (section {})",
                run.to.words(),
                self.sections.len()
            ),
            count_as_number(scroll_view.child_offsets().len()),
        ));
        None
    }
}

fn start_pan(step: Step, scroll_view: &HostScrollView) -> Option<Active> {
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
    let short = (to_fraction - from_fraction).abs() < SHORT_PAN_FRACTION;
    begin_section(
        &format!(
            "{}pan to {}, fed by {}",
            short_words(short),
            to.words(),
            rates.words()
        ),
        SectionKind::App,
    );
    note_cause("driven finger");
    scroll_view.send_pointer_for_measuring(finger(PointerPhase::Down, run.from_x, run.y));
    Some(Active::Pan(run))
}
