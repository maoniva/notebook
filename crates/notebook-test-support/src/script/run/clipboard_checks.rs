use super::ScriptRun;
use crate::script::clipboard_steps::ClipboardStep;

impl ScriptRun {
    pub(super) fn take_clipboard_input(&mut self, step: &ClipboardStep) -> Result<(), String> {
        let reply = match *step {
            ClipboardStep::Answers => self.clipboard.answer(),
            ClipboardStep::Refuses => self.clipboard.refuse(),
            ClipboardStep::Holds { blocks, ref text } => {
                return self.clipboard.hold_counted_blocks(blocks, text);
            }
            ClipboardStep::HoldsPlainText(ref content) => {
                self.clipboard.hold(content.clone());
                return Ok(());
            }
            ClipboardStep::ExpectPlainText(_) | ClipboardStep::ExpectUnanswered(_) => {
                unreachable!("an expectation is checked, not taken")
            }
        };
        let (id, result) = reply?;
        self.last_outcome = Some(self.host.answer_service(id, result)?);
        Ok(())
    }

    pub(super) fn check_clipboard(&self, step: &ClipboardStep) -> Result<(), String> {
        match *step {
            ClipboardStep::ExpectPlainText(ref expected) => {
                self.clipboard.check_plain_text(expected)
            }
            ClipboardStep::ExpectUnanswered(expected) => self.clipboard.check_unanswered(expected),
            ClipboardStep::Answers
            | ClipboardStep::Refuses
            | ClipboardStep::Holds { .. }
            | ClipboardStep::HoldsPlainText(_) => {
                unreachable!("input is taken, not checked")
            }
        }
    }

    pub(super) fn check_note_block_count(
        &self,
        note: usize,
        expected: usize,
    ) -> Result<(), String> {
        let held = self.names.blocks_of(note)?.len();
        if held == expected {
            Ok(())
        } else {
            Err(format!(
                "expected note {note} to hold {expected} blocks, but it holds {held}"
            ))
        }
    }
}
