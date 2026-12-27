use std::time::{Duration, Instant};

use geometry::{Point, Rect, pixels_from_f64};
use host_contract::{
    App, EventOutcome, InputOffset, Key, NamedKey, PointerButton, PointerPhase, TextInputRequest,
    utf16_from_input_offset,
};

use super::{DrivenWindow, DrivenWindowError, failure};
use host_apple::{MarkedText, Utf16Clause, Utf16Document, Utf16Range};
use host_macos::parts::{self, KeyRoute, Typing};
use host_macos::{PlatformKey, key_code_of, modifier_flags, standard_selector};
use host_shared::InputMethodEvent;
use objc2_foundation::NSRange;

const UNNAMED_KEY_CODE: u16 = 0xFFFF;

impl<A: App> DrivenWindow<A> {
    /// Moves the mouse to `x`, `y` device pixels from the app area's top left corner, and tells the app at
    /// once, wherever a button was pressed: the content view holds back the moves of a drag that may move the window.
    /// Gives what the app answered.
    pub fn move_pointer(&mut self, x: f64, y: f64) -> EventOutcome {
        let scale = f64::from(self.host.state().area.scale.0);
        self.taking.pointer = Point::new(pixels_from_f64(x / scale), pixels_from_f64(y / scale));
        self.send_mouse(PointerPhase::Move, None)
    }

    /// Presses a mouse button where the mouse is, and tells the app at once: the content view holds back a press
    /// that may move the window.
    pub fn press_button(&mut self, button: PointerButton) -> EventOutcome {
        self.send_mouse(PointerPhase::Down, Some(button))
    }

    /// Releases a mouse button where the mouse is, and tells the app, which the content view does not after a drag that
    /// moved the window.
    pub fn release_button(&mut self, button: PointerButton) -> EventOutcome {
        self.send_mouse(PointerPhase::Up, Some(button))
    }

    /// Presses `key`, typing `text` if it types, with the modifier keys held, as the content view's `keyDown:` does.
    /// A key the text input system takes is turned into text or a command as `AppKit`'s standard key bindings do
    /// for a keyboard layout that composes nothing. Gives what the app answered to the key or to the command it made,
    /// or `Handled` for text typed.
    pub fn press_key(&mut self, key: Key, text: Option<String>) -> EventOutcome {
        let (key_code, named, ignoring_modifiers) = key_place(key);
        let characters = text.clone().unwrap_or_else(|| ignoring_modifiers.clone());
        let platform_key = PlatformKey {
            key_code,
            characters: &characters,
            characters_ignoring_modifiers: &ignoring_modifiers,
            modifier_flags: modifier_flags(self.taking.modifiers),
        };
        self.follow_app();
        let arrived = Instant::now();
        let route = parts::press_key(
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
    pub fn release_key(&mut self, key: Key) -> EventOutcome {
        let (key_code, _, _) = key_place(key);
        let platform_key = PlatformKey {
            key_code,
            characters: "",
            characters_ignoring_modifiers: "",
            modifier_flags: modifier_flags(self.taking.modifiers),
        };
        parts::release_key(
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

    /// Where the content view puts an input method's window with the caret at `offset`, in the app area, as
    /// `firstRectForCharacterRange:` of an empty range answers before it is moved onto the screen, or `None` when the
    /// app lends no text input document.
    pub fn input_method_place(&mut self, offset: InputOffset) -> Option<Rect> {
        self.host.with_text_input_at(self.time, |document| {
            let unit = utf16_from_input_offset(&whole_text(document), offset);
            parts::first_rect(document, NSRange::new(unit, 0)).0
        })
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

    pub(super) fn follow_app(&mut self) {
        for request in self.host.take_text_input_requests() {
            match request {
                TextInputRequest::Start { .. } => self.taking.text_input_started = true,
                TextInputRequest::Stop => self.taking.text_input_started = false,
                TextInputRequest::EndComposing => {
                    let _ = self.host.with_text_input_at(self.time, unmark);
                }
                TextInputRequest::Changed(_) | TextInputRequest::RaiseKeyboard => {}
            }
        }
        if let Some(shape) = self.host.take_pointer_shape() {
            self.frame_log
                .write_line(&format!("pointer shape shown: {shape:?}"));
        }
        self.change_window_as_the_app_asked();
    }

    fn send_mouse(&mut self, phase: PointerPhase, button: Option<PointerButton>) -> EventOutcome {
        let mouse = parts::mouse_event(
            phase,
            button,
            self.taking.pointer,
            self.taking.modifiers,
            Duration::ZERO,
        );
        let outcome = self.host.send_pointer(mouse, self.time);
        self.follow_app();
        outcome
    }

    fn interpret_key(&mut self, named: Option<NamedKey>, text: Option<String>) -> EventOutcome {
        match (named, text) {
            (Some(named), _) => standard_selector(named, self.taking.modifiers)
                .map_or(EventOutcome::Ignored, |selector| {
                    parts::do_command(&mut self.host, selector, self.time)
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

fn key_place(key: Key) -> (u16, Option<NamedKey>, String) {
    match key {
        Key::Named(named) => (
            key_code_of(named).unwrap_or(UNNAMED_KEY_CODE),
            Some(named),
            String::new(),
        ),
        Key::Character(characters) => (UNNAMED_KEY_CODE, None, characters),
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

fn unmark(document: &mut Utf16Document<'_>) {
    document.unmark_text();
}
