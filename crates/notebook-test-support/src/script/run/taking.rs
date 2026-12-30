use notebook_model::NoteId;

use crate::script::day_picker_steps::take_day_picker_step;
use crate::script::pointer_place::PointerPlace;
use crate::script::steps::{InputStep, Step};
use crate::script::sync_steps::SyncStep;

use super::{ScriptRun, counted_step, let_the_setup_finish, repeating};

impl ScriptRun {
    pub(super) fn take_one(&mut self, step: &Step) -> Result<(), String> {
        let taken = match step {
            Step::RepeatUntilNoFrame(steps) => {
                return repeating::repeat_until_no_frame(self, steps);
            }
            Step::RepeatRounds(rounds, steps) => {
                return repeating::repeat_rounds(self, *rounds, steps);
            }
            Step::Input(InputStep::CountInstructionsFromHere) => {
                let_the_setup_finish();
                self.counting_instructions = true;
                Ok(())
            }
            _ if self.counting_instructions && !step.is_expectation() => {
                self.take_one_counted(step)
            }
            _ => self.take_one_uncounted(step),
        }
        .and_then(|()| self.note_frame_if_drawn());
        self.take_requests();
        let taken = taken.and_then(|()| self.answer_spelling_unless_held());
        let app = self.host.app();
        let notes: Vec<NoteId> = app.notes().iter().map(|summary| summary.id).collect();
        app.with_loaded_run(|run| self.names.follow(&notes, run));
        taken.and_then(|()| self.check_every_control_labelled())
    }

    fn take_one_counted(&mut self, step: &Step) -> Result<(), String> {
        if let Step::Sync(SyncStep::RemoteChangePutsText { block, text }) = step {
            let change = self.remote_change_of_text(*block, text)?;
            return counted_step(|| self.send_remote_change(change));
        }
        let step = self.with_place_found(step)?;
        counted_step(|| self.take_one_uncounted(&step))
    }

    fn with_place_found(&self, step: &Step) -> Result<Step, String> {
        match step {
            Step::Described(step) => self.described_step_at_its_place(step),
            Step::Input(InputStep::Pointer(pointer_step, place)) => {
                let at = PointerPlace::At(self.point_of(*place)?);
                Ok(Step::Input(InputStep::Pointer(*pointer_step, at)))
            }
            _ => Ok(step.clone()),
        }
    }

    pub(super) fn take_one_uncounted(&mut self, step: &Step) -> Result<(), String> {
        match step {
            Step::Input(input) => self.take_input(input),
            Step::Expect(expectation) => self.check(expectation),
            Step::Toolbar(toolbar_step) => self.take_toolbar_step(toolbar_step),
            Step::Touch(touch_step) => self.take_touch_step(touch_step),
            Step::Clipboard(clipboard) if step.is_expectation() => self.check_clipboard(clipboard),
            Step::Clipboard(clipboard) => self.take_clipboard_input(clipboard),
            Step::Scroller(scroller_step) => self.take_scroller_step(scroller_step),
            Step::Sidebar(sidebar_step) => self.take_sidebar_step(sidebar_step),
            Step::MenuBar(menu_bar_step) => self.take_menu_bar_step(menu_bar_step),
            Step::Described(described_step) => self.take_described_step(described_step),
            Step::RepeatUntilNoFrame(steps) => repeating::repeat_until_no_frame(self, steps),
            Step::Spelling(spelling_step) => self.take_spelling_step(spelling_step),
            Step::Sync(sync_step) => self.take_sync_step(sync_step),
            Step::Sheet(sheet_step) => self.take_sheet_step(*sheet_step),
            Step::DayPicker(day_picker_step) => {
                let outcome = take_day_picker_step(self.host.as_mut(), day_picker_step)?;
                self.last_outcome = outcome.or(self.last_outcome);
                Ok(())
            }
            Step::On { .. } => {
                Err("the step names a device, and the scene names no devices".to_owned())
            }
            Step::RepeatRounds(rounds, steps) => repeating::repeat_rounds(self, *rounds, steps),
        }
    }
}
