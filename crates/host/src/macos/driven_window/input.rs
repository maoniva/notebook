use std::time::Instant;

use geometry::Point;
use host_contract::{
    App, EventOutcome, InputOffset, Key, NamedKey, PointerButton, PointerPhase, TextInputRequest,
    utf16_from_input_offset,
};

use super::{DrivenWindow, DrivenWindowError, failure};
use crate::apple::{MarkedText, Utf16Clause, Utf16Document, Utf16Range};
use crate::macos::host_input::{self, KeyRoute, Typing};
use crate::macos::key_presses::{PlatformKey, key_code_of, modifier_flags};
use crate::macos::text_commands::standard_selector;
use crate::platform_input::InputMethodEvent;

/// The key code a driven key press without a name carries: none of the keys the host names.
const UNNAMED_KEY_CODE: u16 = 0xFFFF;

impl<A: App> DrivenWindow<A> {
    /// Moves the mouse to `x`, `y` device pixels from the app area's top left corner, and tells the app as the
    /// content view's `mouseMoved:` and `mouseDragged:` do. Gives what the app answered.
    pub fn move_pointer(&mut self, x: f64, y: f64) -> EventOutcome {
        let scale = f64::from(self.host.state().area.scale.0);
        self.taking.pointer = Point::new(points(x / scale), points(y / scale));
        self.send_mouse(PointerPhase::Move, None)
    }

    /// Presses a mouse button where the mouse is, as the content view's `mouseDown:` does.
    pub fn press_button(&mut self, button: PointerButton) -> EventOutcome {
        self.send_mouse(PointerPhase::Down, Some(button))
    }

    /// Releases a mouse button where the mouse is, as the content view's `mouseUp:` does.
    pub fn release_button(&mut self, button: PointerButton) -> EventOutcome {
        self.send_mouse(PointerPhase::Up, Some(button))
    }

    /// Presses `key`, typing `text` if it types, with the modifier keys held, as the content view's `keyDown:` does.
    /// A key the text input system takes is turned into text or a command as `AppKit`'s standard key bindings do
    /// for a keyboard layout that composes nothing. Gives what the app answered to the key or to the command it made,
    /// or `Handled` for text typed.
    pub fn press_key(&mut self, key: Key, text: Option<String>) -> EventOutcome {
        let (key_code, named) = key_place(&key);
        let ignoring_modifiers = match key {
            Key::Character(characters) => characters,
            Key::Named(_) => String::new(),
        };
        let characters = text.clone().unwrap_or_else(|| ignoring_modifiers.clone());
        let platform_key = PlatformKey {
            key_code,
            characters: &characters,
            characters_ignoring_modifiers: &ignoring_modifiers,
            modifier_flags: modifier_flags(self.taking.modifiers),
        };
        self.follow_app();
        let arrived = Instant::now();
        let route = host_input::press_key(
            &mut self.host,
            &mut self.taking.keys,
            platform_key,
            Typing {
                now: self.time,
                repeat: false,
                started: self.taking.text_input_started,
            },
        );
        let outcome = match route {
            KeyRoute::Taken => EventOutcome::Handled,
            KeyRoute::ToInputSystem => self.interpret_key(named, text),
            KeyRoute::ToPlatform => EventOutcome::Ignored,
        };
        self.frame_log.key_pressed(arrived, Instant::now());
        self.follow_app();
        outcome
    }

    /// Releases `key`, as the content view's `keyUp:` does. Gives `Handled` when the app had its press.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "the same call as the Linux host's driven window, which keeps the key"
    )]
    pub fn release_key(&mut self, key: Key) -> EventOutcome {
        let (key_code, _) = key_place(&key);
        let platform_key = PlatformKey {
            key_code,
            characters: "",
            characters_ignoring_modifiers: "",
            modifier_flags: modifier_flags(self.taking.modifiers),
        };
        host_input::release_key(
            &mut self.host,
            &mut self.taking.keys,
            platform_key,
            self.time,
        );
        self.follow_app();
        EventOutcome::Handled
    }

    /// Puts `text` over the composing text or else the selection, as `insertText:replacementRange:` with no range
    /// does.
    pub fn commit_text(&mut self, text: &str) {
        let _ = self
            .host
            .with_text_input_at(self.time, |document| document.insert_text(text, None));
        self.follow_app();
    }

    /// Passes what an input method sent to the calls of `NSTextInputClient` that `AppKit` would make for it.
    ///
    /// # Errors
    ///
    /// Returns an error for a deletion around the selection, which `AppKit` has no call for.
    pub fn pass_input_method_event(
        &mut self,
        event: InputMethodEvent,
    ) -> Result<(), DrivenWindowError> {
        match event {
            InputMethodEvent::Enabled | InputMethodEvent::Disabled => {}
            InputMethodEvent::Preedit { text, selection } => {
                let end = text.len();
                self.mark_text(&text, selection.unwrap_or((end, end)), &[]);
            }
            InputMethodEvent::ComposedInClauses {
                text,
                selection,
                clauses,
            } => {
                let clauses: Vec<Utf16Clause> = clauses
                    .iter()
                    .map(|clause| Utf16Clause {
                        range: units_in(&text, (clause.range.start.0, clause.range.end.0)),
                        active: clause.active,
                    })
                    .collect();
                self.mark_text(&text, selection, &clauses);
            }
            InputMethodEvent::Commit(text) => self.commit_text(&text),
            InputMethodEvent::CompositionKept => {
                let _ = self.host.with_text_input_at(self.time, unmark);
            }
            InputMethodEvent::TextReplacing { range, text } => {
                let _ = self.host.with_text_input_at(self.time, |document| {
                    let replacement = units_in(&whole_text(document), range);
                    document.insert_text(&text, Some(replacement));
                });
            }
            InputMethodEvent::DeleteSurrounding { .. } => {
                return Err(failure(&format!(
                    "AppKit has no call that deletes around the selection, as in {event:?}"
                )));
            }
        }
        self.follow_app();
        Ok(())
    }

    /// Follows what the app asked of text input, as the content view does after each call: notes whether text
    /// input is started, and keeps the composing text when the app asks the composition to end.
    pub(super) fn follow_app(&mut self) {
        for request in self.host.take_text_input_requests() {
            match request {
                TextInputRequest::Start(_) => self.taking.text_input_started = true,
                TextInputRequest::Stop => self.taking.text_input_started = false,
                TextInputRequest::EndComposing => {
                    let _ = self.host.with_text_input_at(self.time, unmark);
                }
                TextInputRequest::Changed(_) => {}
            }
        }
        if let Some(shape) = self.host.take_pointer_shape() {
            self.frame_log
                .write_line(&format!("pointer shape shown: {shape:?}"));
        }
    }

    fn send_mouse(&mut self, phase: PointerPhase, button: Option<PointerButton>) -> EventOutcome {
        let mouse =
            host_input::mouse_event(phase, button, self.taking.pointer, self.taking.modifiers);
        let outcome = self.host.send_pointer(mouse, self.time);
        self.follow_app();
        outcome
    }

    fn interpret_key(&mut self, named: Option<NamedKey>, text: Option<String>) -> EventOutcome {
        match (named, text) {
            (Some(named), _) => standard_selector(named, self.taking.modifiers)
                .map_or(EventOutcome::Ignored, |selector| {
                    host_input::do_command(&mut self.host, selector, self.time)
                }),
            (None, Some(text)) => {
                self.commit_text(&text);
                EventOutcome::Handled
            }
            (None, None) => EventOutcome::Ignored,
        }
    }

    fn mark_text(&mut self, text: &str, selection: (usize, usize), clauses: &[Utf16Clause]) {
        let selected_in_text = units_in(text, selection);
        let time = self.time;
        let _ = self.host.with_text_input_at(time, |document| {
            document.set_marked_text_in_clauses(
                MarkedText {
                    text,
                    selected_in_text,
                    clauses,
                },
                None,
            );
        });
    }
}

fn key_place(key: &Key) -> (u16, Option<NamedKey>) {
    match key {
        Key::Named(named) => (
            key_code_of(*named).unwrap_or(UNNAMED_KEY_CODE),
            Some(*named),
        ),
        Key::Character(_) => (UNNAMED_KEY_CODE, None),
    }
}

fn units_in(text: &str, bytes: (usize, usize)) -> Utf16Range {
    Utf16Range {
        start: utf16_from_input_offset(text, InputOffset(bytes.0)),
        end: utf16_from_input_offset(text, InputOffset(bytes.1)),
    }
}

fn whole_text(document: &Utf16Document<'_>) -> String {
    document.text(Utf16Range {
        start: 0,
        end: document.len(),
    })
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "a point of the app area is well within an f32's range"
)]
const fn points(value: f64) -> f32 {
    value as f32
}

fn unmark(document: &mut Utf16Document<'_>) {
    document.unmark_text();
}
