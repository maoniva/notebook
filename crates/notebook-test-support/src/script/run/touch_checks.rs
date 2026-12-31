use std::time::Duration;

use host_contract::{App, HitKind, PointerPhase};

use super::ScriptRun;
use crate::script::touch_steps::{Finger, TouchStep};

impl ScriptRun {
    pub(super) fn take_touch_step(&mut self, step: &TouchStep) -> Result<(), String> {
        let outcome = match *step {
            TouchStep::Finger {
                finger,
                phase,
                at,
                told_late_by,
            } => self
                .host
                .send_finger(finger.pointer(), phase, at, told_late_by)?,
            TouchStep::Tap(at) => {
                let touched = self.host.send_finger(
                    Finger::First.pointer(),
                    PointerPhase::Down,
                    at,
                    Duration::ZERO,
                )?;
                self.host.send_finger(
                    Finger::First.pointer(),
                    PointerPhase::Up,
                    at,
                    Duration::ZERO,
                )?;
                touched
            }
            TouchStep::Pan { at, movement } => self.host.pan_platform_finger(at, movement)?,
            TouchStep::ExpectHitKind(at, expected) => {
                let kind = self.host.app().hit_kind(at);
                if kind == expected {
                    return Ok(());
                }
                return Err(format!(
                    "expected {} at {} {}, but the app said {}",
                    hit_kind_words(expected),
                    at.x,
                    at.y,
                    hit_kind_words(kind)
                ));
            }
            TouchStep::ExpectBarePaper(at, expected) => {
                if self.host.app().is_bare_paper(at) == expected {
                    return Ok(());
                }
                let found = if expected { "more than" } else { "only" };
                return Err(format!(
                    "the app said {found} bare paper lies at {} {}",
                    at.x, at.y
                ));
            }
            TouchStep::Contest(_) => return Err(only_on_a_page_of_controls()),
            TouchStep::ExpectTextInputRequests(ref expected) => {
                return self.text_input_requests.check(expected);
            }
        };
        self.last_outcome = Some(outcome);
        Ok(())
    }
}

fn only_on_a_page_of_controls() -> String {
    "only a page of controls takes a step about a contest: the notebook has none yet".to_owned()
}

const fn hit_kind_words(kind: HitKind) -> &'static str {
    match kind {
        HitKind::Text => "text",
        HitKind::TextTakingTaps => "text taking taps",
        HitKind::SelectionHandle => "a selection handle",
        HitKind::Control => "a control",
        HitKind::ControlLettingPans => "a control letting pans",
        HitKind::Toolbar => "the toolbar",
        HitKind::KeepsPans => "a surface that keeps pans",
        HitKind::Background => "background",
    }
}
