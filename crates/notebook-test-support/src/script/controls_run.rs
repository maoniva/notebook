mod layers_on_a_page;
mod platform_steps_on_a_page;

use std::time::Duration;

use drawing_skia::LayerGroupDrawing;
use geometry::Point;
use host_contract::{
    AppArea, ClipboardContent, EventOutcome, HostRequest, Key, KeyEvent, KeyState, Modifiers,
    PointerButton, PointerEvent, PointerId, PointerKind, PointerPhase, ServiceRequest,
    ServiceResult,
};
use host_test::TestHost;
use host_test_apps::{ControlsApp, ControlsPage};
use interface_kit::DescribesControls;
use reactive_values::{CheckSwitch, set_check_switch, set_time_limit_clock};
use stored_images::{DrawnOn, StoredImages};

use crate::layer_checks::LayerChecks;
use crate::script::clipboard_steps::ClipboardStep;
use crate::script::described_steps::DescribedStep;
use crate::script::drawn_in_steps::check_drawn_in;
use crate::script::focus_ring_checks::{check_focus_drawn, check_focus_not_drawn};
use crate::script::frame_checks::{
    check_actions_applied, compare_with_stored_image, no_frame_to_compare, said_drawn_again,
};
use crate::script::haptic_steps::ScriptHaptics;
use crate::script::input_method_steps::InputMethodInput;
use crate::script::platform_steps::change_screen_scale;
use crate::script::pointer_place::{PointerPlace, PointerStep};
use crate::script::run::described_checks::{
    check_described, check_field_selection, middle_of, one_control,
};
use crate::script::run::repeating::{RepeatedSteps, repeat_rounds, repeat_until_no_frame};
use crate::script::run::{CountingStart, counted_step};
use crate::script::scene::{HostKind, Scene};
use crate::script::steps::{Expectation, InputStep, Step};
use crate::script::text_input_checks::{
    ScriptTextInputRequests, check_caret_rect_answered, check_composing_range,
};
use crate::script::touch_steps::{Finger, TouchStep};

/// A script whose scene names a page of controls, run against the kit's test app on the test host.
///
/// It takes the steps a page of controls has: the screen, time, the app area and what covers it, the mouse at a point
/// or on a control, the wheel, keys, fingers, moves of the host's scrollers, the haptics and the text input asked for,
/// what the app describes, and a frame's stored image. The steps about notes fail. The reactive values' time limit
/// reads a stopped clock, so a slow machine does not fail a script.
pub struct ControlsRun {
    host: TestHost<ControlsApp>,
    stored_images: StoredImages,
    last_refresh_drew: Option<bool>,
    last_outcome: Option<EventOutcome>,
    clipboard: Option<ClipboardContent>,
    haptics: ScriptHaptics,
    text_input_requests: ScriptTextInputRequests,
    counting_instructions: bool,
    layer_checks: LayerChecks,
    frame_drawn_unchecked: bool,
}

impl ControlsRun {
    /// Starts the test app on the scene's page under `host`.
    pub fn start(
        scene: &Scene,
        page: ControlsPage,
        host: HostKind,
        stored_images: &StoredImages,
    ) -> Self {
        set_value_checks(scene.counting_start.check_switch());
        let state = scene.host_state(host);
        let host = scene.counting_start.launch(|| {
            let app = ControlsApp::new(page).with_layers_off(scene.layers_off);
            TestHost::new(app, state)
        });
        let mut run = Self {
            host,
            stored_images: stored_images.clone(),
            last_refresh_drew: None,
            last_outcome: None,
            clipboard: None,
            haptics: ScriptHaptics::default(),
            text_input_requests: ScriptTextInputRequests::default(),
            counting_instructions: scene.counting_start == CountingStart::Launch,
            layer_checks: LayerChecks::within(scene.memory_limit),
            frame_drawn_unchecked: false,
        };
        if scene.layer_group_drawing == LayerGroupDrawing::FromKeptImages {
            run.host.draw_from_kept_images();
        }
        run.host.set_memory_limit(scene.memory_limit);
        run.host.take_requests();
        run
    }

    /// Takes one step, saying what differed if it is not met. Once the script counts instructions, a step that is not
    /// an expectation is counted, after the place of a control it names is found.
    pub fn take(&mut self, step: &Step) -> Result<(), String> {
        let taken = match step {
            Step::RepeatUntilNoFrame(steps) => return repeat_until_no_frame(self, steps),
            Step::RepeatRounds(rounds, steps) => return repeat_rounds(self, *rounds, steps),
            Step::Input(InputStep::CountInstructionsFromHere) => {
                self.counting_instructions = true;
                Ok(())
            }
            _ if self.counting_instructions && !step.is_expectation() => {
                let step = self.with_place_found(step)?;
                counted_step(|| self.take_one(&step))
            }
            _ => self.take_one(step),
        };
        self.answer_clipboard();
        taken
            .and_then(|()| self.check_layers_if_drawn())
            .and_then(|()| self.check_every_control_labelled())
    }

    fn with_place_found(&self, step: &Step) -> Result<Step, String> {
        let Step::Described(DescribedStep::Mouse(pointer_step, name)) = step else {
            return Ok(step.clone());
        };
        let descriptions = self.host.app().control_descriptions();
        let at = middle_of(one_control(descriptions.as_slice(), name)?, name)?;
        Ok(Step::Input(InputStep::Pointer(
            *pointer_step,
            PointerPlace::At(at),
        )))
    }

    fn take_one(&mut self, step: &Step) -> Result<(), String> {
        match step {
            Step::Input(input) => self.take_input(input),
            Step::Expect(expectation) => self.check(expectation),
            Step::Described(described) => self.take_described(described),
            Step::Touch(TouchStep::Finger { finger, phase, at }) => {
                self.use_finger(*finger, *phase, *at);
                Ok(())
            }
            Step::Touch(TouchStep::ExpectTextInputRequests(expected)) => {
                self.text_input_requests.check(expected)
            }
            Step::Scroller(scroller_step) => self.take_scroller_step(scroller_step),
            Step::Toolbar(platform_step) => self.take_platform_step(platform_step),
            Step::Clipboard(ClipboardStep::ExpectPlainText(expected)) => {
                self.check_clipboard(expected)
            }
            _ => Err(not_on_a_page()),
        }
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
                let drew = self.host.refresh().is_some();
                self.last_refresh_drew = Some(drew);
                self.frame_drawn_unchecked = drew;
                return Ok(());
            }
            InputStep::ForceFrame => {
                self.host.force_frame();
                self.frame_drawn_unchecked = true;
                return Ok(());
            }
            InputStep::Wait(duration) => {
                self.host.advance_time(*duration);
                self.haptics.wait(*duration);
                return Ok(());
            }
            InputStep::AppArea(size) => {
                let area = self.host.state().area;
                self.set_app_area(AppArea {
                    size: *size,
                    ..area
                })
            }
            InputStep::Appearance(appearance) => {
                let mut state = self.host.state().clone();
                state.preferences.appearance = *appearance;
                self.host.set_state(state)
            }
            InputStep::MemoryWarning => {
                self.layer_checks.take_memory_warning();
                self.host.send_memory_warning()
            }
            InputStep::ScreenScale(scale) => change_screen_scale(&mut self.host, *scale),
            InputStep::Scroll { delta, at } => self.scroll(*delta, *at),
            InputStep::Pointer(pointer_step, PointerPlace::At(point)) => {
                self.use_mouse(*pointer_step, *point)
            }
            InputStep::PressKey(key) => self.press_key(key),
            InputStep::Type(text) => self.type_text(text),
            InputStep::InputMethodCommits(text) => {
                self.with_text_input()?;
                self.host.commit_text(text);
                EventOutcome::Handled
            }
            InputStep::InputMethod(input) => self.use_input_method(input)?,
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
            DescribedStep::ExpectFocusDrawn(name) => check_focus_drawn(
                described,
                name,
                self.host.last_frame(),
                self.host.state().preferences.appearance,
            ),
            DescribedStep::ExpectFocusNotDrawn(name) => {
                check_focus_not_drawn(described, name, self.host.last_frame())
            }
            DescribedStep::ExpectFieldSelection { anchor, head } => {
                let selection = self.host.text_input().map(|document| document.selection());
                check_field_selection(selection, *anchor, *head)
            }
            DescribedStep::Tap(_) | DescribedStep::FingerDown(_) => Err(not_on_a_page()),
        }
    }

    fn check(&mut self, expectation: &Expectation) -> Result<(), String> {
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
            Expectation::FrameLike(name) => self.check_frame_like(name),
            Expectation::DrawnIn(expected) => check_drawn_in(
                self.host.last_frame(),
                self.host.state().preferences.appearance,
                expected,
            ),
            Expectation::Outcome(expected) => match self.last_outcome {
                Some(outcome) if outcome == *expected => Ok(()),
                Some(outcome) => Err(format!(
                    "expected the last input {expected:?}, but the app answered {outcome:?}"
                )),
                None => Err("expected an outcome, but no input has been sent".to_owned()),
            },
            Expectation::ComposingRange(expected) => {
                let composing = self
                    .host
                    .text_input()
                    .and_then(|document| document.composing_range());
                check_composing_range(composing, *expected)
            }
            Expectation::CaretRectAnswered { offset, rect } => {
                let document = self.host.text_input();
                let answered = document.map(|document| document.caret_rect(*offset));
                check_caret_rect_answered(answered, *offset, *rect)
            }
            Expectation::DrawnAgain(expected) => self.check_drawn_again(expected),
            Expectation::Haptics(expected) => self.haptics.check(expected, self.host.state()),
            Expectation::KeptImagesDrawnOrLetGo(expected) => self.check_kept_images(expected),
            Expectation::LayerGroupsCovering(expected) => self.check_layer_groups(expected),
            Expectation::ActionsApplied(expected) => self.check_actions_applied(expected),
            _ => Err(not_on_a_page()),
        }
    }

    fn check_frame_like(&self, name: &str) -> Result<(), String> {
        let image = self
            .host
            .last_image()
            .ok_or_else(|| no_frame_to_compare(name))?;
        compare_with_stored_image(&self.stored_images, name, image, DrawnOn::Processor)
    }

    fn check_actions_applied(&self, expected: &[String]) -> Result<(), String> {
        check_actions_applied(self.host.app().actions_applied(), expected)
    }

    fn check_drawn_again(&self, expected: &[String]) -> Result<(), String> {
        let drawn = self.host.app().drawn_again();
        if drawn == expected {
            return Ok(());
        }
        Err(format!(
            "expected {}, but the last frame drew {}",
            said_drawn_again(expected),
            said_drawn_again(drawn)
        ))
    }

    fn with_text_input(&mut self) -> Result<(), String> {
        if self.host.text_input_content_type().is_some() && self.host.text_input().is_some() {
            return Ok(());
        }
        Err("expected text input started on a text field, but nothing takes text".to_owned())
    }

    fn use_input_method(&mut self, input: &InputMethodInput) -> Result<EventOutcome, String> {
        self.with_text_input()?;
        match input {
            InputMethodInput::Composes {
                text,
                selection_in_text,
                clauses,
            } => self.host.compose(text, *selection_in_text, clauses.clone()),
            InputMethodInput::EndsComposing => self.host.end_composing(),
            InputMethodInput::DeletesAroundSelection {
                before_bytes,
                after_bytes,
            } => self.host.delete_surrounding(*before_bytes, *after_bytes),
            InputMethodInput::Replaces { range, text } => self.host.replace_text(*range, text),
            InputMethodInput::Corrects { range, text } => {
                self.host.replace_text_as_own_step(*range, text);
            }
            InputMethodInput::PutsSuggestionOverSelection(text) => {
                self.host.replace_selection_as_own_step(text);
            }
        }
        Ok(EventOutcome::Handled)
    }

    fn type_text(&mut self, text: &str) -> EventOutcome {
        let mut outcome = EventOutcome::Ignored;
        for character in text.chars() {
            let typed = character.to_string();
            let pressed = KeyEvent {
                key: Key::Character(typed.clone()),
                state: KeyState::Pressed,
                repeat: false,
                modifiers: Modifiers::NONE,
                text: Some(typed),
            };
            let released = KeyEvent {
                state: KeyState::Released,
                text: None,
                ..pressed.clone()
            };
            outcome = self.host.send_key(pressed).unwrap_or(EventOutcome::Ignored);
            self.host.send_key(released);
        }
        outcome
    }

    fn answer_clipboard(&mut self) {
        loop {
            let requests = self.host.take_requests();
            self.haptics.take_requests(&requests);
            self.text_input_requests.take_requests(&requests);
            let services: Vec<_> = requests
                .into_iter()
                .filter_map(|request| match request {
                    HostRequest::Service { id, service } => Some((id, service)),
                    _ => None,
                })
                .collect();
            if services.is_empty() {
                return;
            }
            for (id, service) in services {
                let result = match service {
                    ServiceRequest::WriteClipboard(content) => {
                        self.clipboard = Some(content);
                        ServiceResult::ClipboardWritten
                    }
                    ServiceRequest::ReadClipboard { .. } => ServiceResult::ClipboardRead(
                        self.clipboard.clone().unwrap_or(ClipboardContent {
                            representations: Vec::new(),
                        }),
                    ),
                    _ => continue,
                };
                self.host.answer_service(id, result);
            }
        }
    }

    fn check_clipboard(&self, expected: &str) -> Result<(), String> {
        let held = self
            .clipboard
            .as_ref()
            .and_then(ClipboardContent::plain_text);
        if held == Some(expected) {
            return Ok(());
        }
        Err(format!(
            "expected the clipboard to hold the plain text {expected:?}, but it holds {held:?}"
        ))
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
            PointerStep::LoneButton(phase) => {
                let (phase, button) = phase.pointer_phase_and_button();
                send(phase, button)
            }
        }
    }

    fn use_finger(&mut self, finger: Finger, phase: PointerPhase, at: Point) {
        let outcome = self.host.send_pointer(PointerEvent {
            pointer: finger.pointer(),
            kind: PointerKind::Finger,
            phase,
            position: at,
            button: matches!(phase, PointerPhase::Down | PointerPhase::Up)
                .then_some(PointerButton::Primary),
            modifiers: Modifiers::NONE,
        });
        self.last_outcome = Some(outcome);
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

pub(super) fn set_value_checks(switch: CheckSwitch) {
    set_check_switch(switch);
    set_time_limit_clock(stopped_clock);
}

const fn stopped_clock() -> Duration {
    Duration::ZERO
}

impl RepeatedSteps for ControlsRun {
    fn take_repeated(&mut self, step: &Step) -> Result<(), String> {
        self.take(step)
    }

    fn last_refresh_drew(&self) -> Option<bool> {
        self.last_refresh_drew
    }
}
