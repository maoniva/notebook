use geometry::Point;
use host_contract::{
    EventOutcome, KeyEvent, KeyState, Modifiers, PointerButton, PointerEvent, PointerId,
    PointerKind, PointerPhase, ScrollDelta, ScrollEvent, ScrollPhase, Scrolling,
};
use host_test::TestHost;
use host_test_apps::{ControlsApp, ControlsPage};
use interface_kit::DescribesControls;

use crate::script::described_steps::DescribedStep;
use crate::script::pointer_place::{PointerPlace, PointerStep};
use crate::script::run::described_checks::{check_described, middle_of, one_control};
use crate::script::scene::{HostKind, Scene};
use crate::script::steps::{Expectation, InputStep, Step};

/// A script whose scene names a page of controls, run against the kit's test app on the test host.
///
/// It takes the steps a page of controls has: the screen, time, the app area, the mouse at a point or on a control,
/// the wheel, keys, and what the app describes. The steps about notes fail.
pub struct ControlsRun {
    host: TestHost<ControlsApp>,
    last_refresh_drew: Option<bool>,
    last_outcome: Option<EventOutcome>,
}

impl ControlsRun {
    /// Starts the test app on the scene's page under `host`.
    pub fn start(scene: &Scene, page: ControlsPage, host: HostKind) -> Self {
        let app = ControlsApp::new(page);
        let state = host.state_at(scene.app_area, scene.scale);
        let mut run = Self {
            host: TestHost::new(app, state),
            last_refresh_drew: None,
            last_outcome: None,
        };
        run.host.take_requests();
        run
    }

    /// Takes one step, saying what differed if it is not met.
    pub fn take(&mut self, step: &Step) -> Result<(), String> {
        let taken = match step {
            Step::Input(input) => self.take_input(input),
            Step::Expect(expectation) => self.check(expectation),
            Step::Described(described) => self.take_described(described),
            _ => Err(not_on_a_page()),
        };
        self.host.take_requests();
        taken.and_then(|()| self.check_every_control_labelled())
    }

    /// Ends the run once every step has passed, failing when the app asks for a frame unlike the last.
    pub fn finish(&mut self) -> Result<(), String> {
        let on_screen = self.host.last_frame().cloned();
        match self.host.refresh() {
            Some(frame) if Some(frame) != on_screen.as_ref() => {
                Err("the app asked for a frame that differs from the one on screen".to_owned())
            }
            _ => Ok(()),
        }
    }

    fn take_input(&mut self, input: &InputStep) -> Result<(), String> {
        let outcome = match input {
            InputStep::Refresh => {
                self.last_refresh_drew = Some(self.host.refresh().is_some());
                return Ok(());
            }
            InputStep::ForceFrame => {
                self.host.force_frame();
                return Ok(());
            }
            InputStep::Wait(duration) => {
                self.host.advance_time(*duration);
                return Ok(());
            }
            InputStep::AppArea(size) => {
                let mut state = self.host.state();
                state.area.size = *size;
                self.host.set_state(state)
            }
            InputStep::Scroll { delta, at } => self.scroll(*delta, *at),
            InputStep::Pointer(pointer_step, PointerPlace::At(point)) => {
                self.use_mouse(*pointer_step, *point)
            }
            InputStep::PressKey(key) => self.press_key(key),
            _ => return Err(not_on_a_page()),
        };
        self.last_outcome = Some(outcome);
        Ok(())
    }

    fn take_described(&mut self, step: &DescribedStep) -> Result<(), String> {
        let descriptions = self.host.app().control_descriptions();
        let described = descriptions.as_slice();
        match step {
            DescribedStep::Mouse(pointer_step, name) => {
                let at = middle_of(one_control(described, name)?, name)?;
                let outcome = self.use_mouse(*pointer_step, at);
                self.last_outcome = Some(outcome);
                Ok(())
            }
            DescribedStep::Expect(expectation) => check_described(described, expectation),
            DescribedStep::Tap(_) | DescribedStep::FingerDown(_) => Err(not_on_a_page()),
        }
    }

    fn check(&self, expectation: &Expectation) -> Result<(), String> {
        match expectation {
            Expectation::Frame | Expectation::NoFrame => {
                let expected = *expectation == Expectation::Frame;
                match self.last_refresh_drew {
                    Some(drew) if drew == expected => Ok(()),
                    Some(drew) => Err(format!(
                        "expected {}, but the app asked for {}",
                        if expected { "a frame" } else { "no frame" },
                        if drew { "one" } else { "none" }
                    )),
                    None => Err("expected a refresh, but the script has not refreshed".to_owned()),
                }
            }
            Expectation::Outcome(expected) => match self.last_outcome {
                Some(outcome) if outcome == *expected => Ok(()),
                Some(outcome) => Err(format!(
                    "expected the last input {expected:?}, but the app answered {outcome:?}"
                )),
                None => Err("expected an outcome, but no input has been sent".to_owned()),
            },
            _ => Err(not_on_a_page()),
        }
    }

    fn check_every_control_labelled(&self) -> Result<(), String> {
        let descriptions = self.host.app().control_descriptions();
        descriptions.unlabelled().first().map_or(Ok(()), |first| {
            Err(format!(
                "every control has a label, but the app describes the control \"{}\", part {}, with none",
                first.control, first.part
            ))
        })
    }

    fn scroll(&mut self, delta: ScrollDelta, at: Option<Point>) -> EventOutcome {
        let state = self.host.state();
        let middle = Point::new(state.area.size.width / 2.0, state.area.size.height / 2.0);
        let scroll = ScrollEvent {
            delta,
            phase: ScrollPhase::Wheel,
            position: at.unwrap_or(middle),
            modifiers: Modifiers::NONE,
        };
        if state.abilities.scrolling == Scrolling::HostScroller {
            self.host.turn_platform_wheel(scroll)
        } else {
            self.host.send_scroll(scroll)
        }
    }

    fn use_mouse(&mut self, step: PointerStep, at: Point) -> EventOutcome {
        let mut send = |phase, button| {
            self.host.send_pointer(PointerEvent {
                pointer: PointerId(0),
                kind: PointerKind::Mouse,
                phase,
                position: at,
                button,
                modifiers: Modifiers::NONE,
            })
        };
        let primary = Some(PointerButton::Primary);
        match step {
            PointerStep::Move => send(PointerPhase::Move, None),
            PointerStep::Press => send(PointerPhase::Down, primary),
            PointerStep::Release => send(PointerPhase::Up, primary),
            PointerStep::Click | PointerStep::ShiftClick => {
                let pressed = send(PointerPhase::Down, primary);
                send(PointerPhase::Up, primary);
                pressed
            }
            PointerStep::RightClick => {
                let secondary = Some(PointerButton::Secondary);
                let pressed = send(PointerPhase::Down, secondary);
                send(PointerPhase::Up, secondary);
                pressed
            }
        }
    }

    fn press_key(&mut self, key: &KeyEvent) -> EventOutcome {
        let outcome = self
            .host
            .send_key(key.clone())
            .unwrap_or(EventOutcome::Ignored);
        self.host.send_key(KeyEvent {
            state: KeyState::Released,
            ..key.clone()
        });
        outcome
    }
}

fn not_on_a_page() -> String {
    "a page of controls takes no such step: it is one for the notebook".to_owned()
}
