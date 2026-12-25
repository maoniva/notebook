use super::ScriptRun;
use crate::script::spelling_steps::{SpellingStep, check_underlined};

impl ScriptRun {
    pub(super) fn take_spelling_step(&mut self, step: &SpellingStep) -> Result<(), String> {
        match step {
            SpellingStep::CheckerAnswers => {
                let (id, result) = self.spell_checker.answer()?;
                self.last_outcome = Some(self.host.answer_service(id, result)?);
                Ok(())
            }
            SpellingStep::CheckerRefuses => {
                let (id, result) = self.spell_checker.refuse()?;
                self.last_outcome = Some(self.host.answer_service(id, result)?);
                Ok(())
            }
            SpellingStep::CheckerHoldsAnswers => {
                self.spell_checker.hold_answers();
                Ok(())
            }
            SpellingStep::ExpectAskedAbout(texts) => self.spell_checker.check_asked_about(texts),
            SpellingStep::ExpectLearned(words) => self.spell_checker.check_learned(words),
            SpellingStep::ExpectUnderlined(words) => {
                check_underlined(self.host.last_frame(), self.appearance_drawn_in(), words)
            }
        }
    }

    pub(super) fn answer_spelling_unless_held(&mut self) -> Result<(), String> {
        while let Some((id, result)) = self.spell_checker.answer_unless_held() {
            self.host.answer_service(id, result)?;
            self.take_requests();
        }
        Ok(())
    }
}
