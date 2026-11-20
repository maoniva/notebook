use host_contract::{App, EventOutcome, Key};

use super::DrivenWindow;
use crate::desktop::DesktopError;
use crate::desktop::window_host::{InputMethodEvent, KeyPress, winit_sends};

impl<A: App> DrivenWindow<A> {
    /// Presses `key`, which types `text` if it types, as the platform reports it, and gives what the app answered.
    pub fn press_key(&mut self, key: Key, text: Option<String>) -> EventOutcome {
        let press = KeyPress {
            key,
            text,
            repeat: false,
        };
        let outcome = self.parts.host.press_key(press, self.parts.time);
        self.end_turn();
        outcome
    }

    /// Commits `text` from an input method, as the platform reports it.
    pub fn commit_text(&mut self, text: &str) {
        self.parts.host.commit_text(text, self.parts.time);
        self.end_turn();
    }

    /// Passes on what an input method sent, as the platform reports it.
    ///
    /// # Errors
    ///
    /// Returns an error for a call of `AppKit`'s that winit has none for, such as composing text in clauses.
    pub fn pass_input_method_event(&mut self, event: InputMethodEvent) -> Result<(), DesktopError> {
        if !winit_sends(&event) {
            return Err(DesktopError::from_platform(format!(
                "winit has no input method event for {event:?}"
            )));
        }
        self.parts
            .host
            .pass_input_method_event(event, self.parts.time);
        self.end_turn();
        Ok(())
    }

    /// Releases `key`, as the platform reports it, and gives what the app answered.
    pub fn release_key(&mut self, key: Key) -> EventOutcome {
        let outcome = self.parts.host.release_key(key, self.parts.time);
        self.end_turn();
        outcome
    }
}
