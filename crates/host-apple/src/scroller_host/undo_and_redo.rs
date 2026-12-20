use host_contract::{App, EventOutcome, HostTime, TextCommand, TextInputDocument};

use super::ScrollerHost;

/// What the platform's undo manager asks and calls. The app keeps the only history: each answer is the app's text
/// input document's at that moment, and each call is one command to the app.
impl<A: App> ScrollerHost<A> {
    /// Whether what has the keyboard's focus has a step to undo.
    pub fn can_undo(&mut self, now: HostTime) -> bool {
        self.document_says(now, |document| document.has_step_to_undo())
    }

    /// Whether what has the keyboard's focus has a step to redo.
    pub fn can_redo(&mut self, now: HostTime) -> bool {
        self.document_says(now, |document| document.has_step_to_redo())
    }

    /// Sends the app one Undo, unless there is no step to undo.
    pub fn undo(&mut self, now: HostTime) -> EventOutcome {
        if self.can_undo(now) {
            self.send_text_command(TextCommand::Undo, now)
        } else {
            EventOutcome::Ignored
        }
    }

    /// Sends the app one Redo, unless there is no step to redo.
    pub fn redo(&mut self, now: HostTime) -> EventOutcome {
        if self.can_redo(now) {
            self.send_text_command(TextCommand::Redo, now)
        } else {
            EventOutcome::Ignored
        }
    }

    fn document_says(
        &mut self,
        now: HostTime,
        answer: impl FnOnce(&dyn TextInputDocument) -> bool,
    ) -> bool {
        let says = self
            .app
            .text_input_at(now)
            .is_some_and(|document| answer(document));
        self.take_app_requests();
        says
    }
}
