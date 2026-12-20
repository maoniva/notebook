use host_contract::{App, EventOutcome, HostTime, TextCommand};

use crate::ScrollerHost;

impl<A: App> ScrollerHost<A> {
    /// Whether what has the keyboard's focus has a step to undo, as the app's text input document says now: what the
    /// platform's undo manager answers, so that the app keeps the only history.
    pub fn can_undo(&mut self, now: HostTime) -> bool {
        self.with_text_input_at(now, |document| document.has_step_to_undo())
            .unwrap_or(false)
    }

    /// Whether what has the keyboard's focus has a step to redo.
    pub fn can_redo(&mut self, now: HostTime) -> bool {
        self.with_text_input_at(now, |document| document.has_step_to_redo())
            .unwrap_or(false)
    }

    /// Sends the app one Undo, unless there is no step to undo.
    pub fn undo(&mut self, now: HostTime) -> EventOutcome {
        let has_step = self.can_undo(now);
        self.send_command_if(has_step, TextCommand::Undo, now)
    }

    /// Sends the app one Redo, unless there is no step to redo.
    pub fn redo(&mut self, now: HostTime) -> EventOutcome {
        let has_step = self.can_redo(now);
        self.send_command_if(has_step, TextCommand::Redo, now)
    }

    fn send_command_if(
        &mut self,
        has_step: bool,
        command: TextCommand,
        now: HostTime,
    ) -> EventOutcome {
        if has_step {
            self.send_text_command(command, now)
        } else {
            EventOutcome::Ignored
        }
    }
}
