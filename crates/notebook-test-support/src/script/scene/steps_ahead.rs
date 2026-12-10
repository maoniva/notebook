use super::{CountingStart, Scene};
use crate::script::steps::{InputStep, Step};
use crate::script::sync_steps::SyncStep;

impl Scene {
    /// Sets what the launch must know of `step`, a step of the script after it, the words `text`.
    pub fn prepare_for(&mut self, step: &Step, text: &str) {
        if self.test_host_step.is_none() && step.only_the_test_host_takes() {
            self.test_host_step = Some(text.to_owned());
        }
        self.sync_engine_scripted |=
            matches!(step, Step::Sync(SyncStep::RemoteChangePutsText { .. }));
        if self.counting_start == CountingStart::Never && starts_counting(step) {
            self.counting_start = CountingStart::Step;
        }
    }
}

fn starts_counting(step: &Step) -> bool {
    match step {
        Step::Input(InputStep::CountInstructionsFromHere) => true,
        Step::On { step, .. } => starts_counting(step),
        Step::RepeatUntilNoFrame(steps) | Step::RepeatRounds(_, steps) => {
            steps.iter().any(starts_counting)
        }
        _ => false,
    }
}
