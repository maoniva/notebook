use host_contract::EventOutcome;
use interface_kit::{ControlDescriptions, DescribesControls};

use super::{ControlsRun, not_on_a_page};
use crate::script::described_steps::DescribedStep;
use crate::script::focus_ring_checks::{check_focus_drawn, check_focus_not_drawn};
use crate::script::pointer_place::PointerPlace;
use crate::script::run::described_checks::{
    check_described, check_field_selection, middle_of, one_control,
};
use crate::script::shown_by_platform_controls::{
    StepOnShownByPlatform, step_on_shown_by_platform, with_shown_by_platform,
};
use crate::script::steps::{InputStep, Step};

impl ControlsRun {
    pub(super) fn with_place_found(&self, step: &Step) -> Result<Step, String> {
        let Step::Described(described_step @ DescribedStep::Mouse(pointer_step, name)) = step
        else {
            return Ok(step.clone());
        };
        let descriptions = self.described_controls();
        let described = descriptions.as_slice();
        if step_on_shown_by_platform(described_step, described).is_some() {
            return Ok(step.clone());
        }
        let at = middle_of(one_control(described, name)?, name)?;
        Ok(Step::Input(InputStep::Pointer(
            *pointer_step,
            PointerPlace::At(at),
        )))
    }

    fn described_controls(&self) -> ControlDescriptions {
        let described = self.host.app().control_descriptions();
        with_shown_by_platform(
            described,
            self.host.platform_menu(),
            self.host.platform_alert(),
        )
    }

    pub(super) fn take_described(&mut self, step: &DescribedStep) -> Result<(), String> {
        let descriptions = self.described_controls();
        let described = descriptions.as_slice();
        if let Some(on_shown) = step_on_shown_by_platform(step, described) {
            self.last_outcome = Some(match on_shown {
                StepOnShownByPlatform::ChoosesMenuItem(place) => {
                    self.host.choose_platform_menu_item(place)
                }
                StepOnShownByPlatform::PressesAlertButton(place) => {
                    self.host.press_platform_alert_button(place)
                }
                StepOnShownByPlatform::Nothing => EventOutcome::Handled,
            });
            return Ok(());
        }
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
                let of_alert = self.host.platform_alert_field_selection();
                let selection = of_alert
                    .or_else(|| self.host.text_input().map(|document| document.selection()));
                check_field_selection(selection, *anchor, *head)
            }
            DescribedStep::Tap(_) | DescribedStep::FingerDown(_) => Err(not_on_a_page()),
        }
    }
}
