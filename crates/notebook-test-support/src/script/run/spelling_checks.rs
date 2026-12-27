use host_contract::{RequestId, ServiceResult};

use host_test::PlatformReplacementKind;

use super::ScriptRun;
use crate::script::spelling_steps::{
    SpellingStep, UnderlinedWord, check_underlined, underlined_words,
};

impl ScriptRun {
    pub(super) fn take_spelling_step(&mut self, step: &SpellingStep) -> Result<(), String> {
        match step {
            SpellingStep::CheckerAnswers => {
                let (id, result) = self.spell_checker.answer()?;
                self.pass_spelling_answer(id, result)
            }
            SpellingStep::CheckerRefuses => {
                let (id, result) = self.spell_checker.refuse()?;
                self.pass_spelling_answer(id, result)
            }
            SpellingStep::CheckerHoldsAnswers => {
                self.spell_checker.hold_answers();
                Ok(())
            }
            SpellingStep::PlatformReplacementSwitch(kind, on) => {
                self.spell_checker.switch(*kind, *on);
                if matches!(
                    kind,
                    PlatformReplacementKind::CorrectedWords | PlatformReplacementKind::Capitals
                ) {
                    self.host.turn_typing_switch(*kind, *on)?;
                }
                Ok(())
            }
            SpellingStep::ExpectAskedAbout(texts) => self.spell_checker.check_asked_about(texts),
            SpellingStep::ExpectLearned(words) => self.spell_checker.check_learned(words),
            SpellingStep::ExpectKeyboardCapitalizes(capitalize) => self
                .text_input_requests
                .check_keyboard_capitalizes(*capitalize),
            SpellingStep::ExpectUnderlined(words) => {
                check_underlined(self.host.last_frame(), self.appearance_drawn_in(), words)
            }
        }
    }

    /// The misspelled words the last frame underlined, in drawing order.
    pub fn underlined_words(&self) -> Vec<UnderlinedWord> {
        self.host.last_frame().map_or_else(Vec::new, |frame| {
            underlined_words(frame, self.appearance_drawn_in())
        })
    }

    fn pass_spelling_answer(&mut self, id: RequestId, result: ServiceResult) -> Result<(), String> {
        self.last_outcome = Some(self.host.answer_service(id, result)?);
        Ok(())
    }

    pub(super) fn answer_spelling_unless_held(&mut self) -> Result<(), String> {
        while let Some((id, result)) = self.spell_checker.answer_unless_held() {
            self.host.answer_service(id, result)?;
            self.take_requests();
        }
        Ok(())
    }
}
