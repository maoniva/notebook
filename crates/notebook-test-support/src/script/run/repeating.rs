use crate::script::steps::{InputStep, Step};

use super::ScriptRun;

pub const MOST_REPEATS: u32 = 100_000;

impl ScriptRun {
    pub(super) fn repeat_until_no_frame(&mut self, steps: &[Step]) -> Result<(), String> {
        for round in 1..=MOST_REPEATS {
            for step in steps {
                self.take_one(step)
                    .map_err(|message| format!("in round {round}, {message}"))?;
                if *step == Step::Input(InputStep::Refresh) && self.last_refresh_drew == Some(false)
                {
                    return Ok(());
                }
            }
        }
        Err(format!(
            "expected a refresh to draw no frame within {MOST_REPEATS} rounds, but each drew one"
        ))
    }

    pub(super) fn repeat_rounds(&mut self, rounds: u32, steps: &[Step]) -> Result<(), String> {
        for round in 1..=rounds {
            for step in steps {
                self.take_one(step)
                    .map_err(|message| format!("in round {round}, {message}"))?;
            }
        }
        Ok(())
    }
}
