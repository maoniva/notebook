use host_contract::{App, HitKind, HostRequest, PointerPhase};

use super::ScriptRun;
use crate::script::touch_steps::{Finger, TouchStep, WrittenTextInputRequest};

impl ScriptRun {
    pub(super) fn take_touch_step(&mut self, step: &TouchStep) -> Result<(), String> {
        let outcome = match *step {
            TouchStep::Finger { finger, phase, at } => {
                self.host.send_finger(finger.pointer(), phase, at)?
            }
            TouchStep::Tap(at) => {
                let touched =
                    self.host
                        .send_finger(Finger::First.pointer(), PointerPhase::Down, at)?;
                self.host
                    .send_finger(Finger::First.pointer(), PointerPhase::Up, at)?;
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
            TouchStep::ExpectTextInputRequests(ref expected) => {
                return self.check_text_input_requests(expected);
            }
        };
        self.last_outcome = Some(outcome);
        Ok(())
    }

    pub(super) fn note_text_input_requests(&mut self, requests: &[HostRequest]) {
        for request in requests {
            if let HostRequest::TextInput(text_input) = request {
                self.text_input_requests
                    .push(WrittenTextInputRequest(text_input).to_string());
            }
        }
    }

    fn check_text_input_requests(&mut self, expected: &[String]) -> Result<(), String> {
        let made = std::mem::take(&mut self.text_input_requests);
        if made == expected {
            return Ok(());
        }
        let said = |requests: &[String]| {
            if requests.is_empty() {
                "none".to_owned()
            } else {
                requests.join(", ")
            }
        };
        Err(format!(
            "expected the text input requests {}, but the app made {}",
            said(expected),
            said(&made)
        ))
    }
}

const fn hit_kind_words(kind: HitKind) -> &'static str {
    match kind {
        HitKind::Text => "text",
        HitKind::Control => "a control",
        HitKind::Toolbar => "the toolbar",
        HitKind::Background => "background",
    }
}
