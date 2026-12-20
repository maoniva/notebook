use host_contract::{InputOffset, InputRange, TextInputDocument as _};

use crate::script::generated_undo_run::acting::{
    Acting, Burst, Effect, KEYS_THAT_SELECT_ALL_BEFORE_THE_BLOCK, PAUSE_THAT_ENDS_A_STEP_MS,
    Pointer, Press,
};
use crate::script::generated_undo_run::schedule::DoingInText;

const TYPING_THAT_ENDS_AT_THE_NEXT_WORD_MS: u32 = 10_000;

const BLOCK_CHANGES: [&str; 6] = [
    "move blocks up",
    "move blocks down",
    "indent",
    "outdent",
    "bold",
    "highlight",
];

const CARET_MOVES: [&str; 7] = [
    "move up",
    "move down",
    "move left",
    "move to note start",
    "move to note end",
    "move word left",
    "move to notebook end",
];

impl Acting {
    pub(super) fn act_on_text(&mut self, doing: DoingInText, choice: usize) -> Result<(), String> {
        if !self.give_text_the_focus()? {
            return Ok(());
        }
        if self.selects_across_notes() || (doing == DoingInText::CorrectWord && self.selects_text())
        {
            self.act(Effect::Moves, "press keys for move right")?;
        }
        match doing {
            DoingInText::TypeWord => self.type_word(),
            DoingInText::TypeWordsForTenSeconds => self.type_words_for_ten_seconds(),
            DoingInText::TypeLetter => self.act(Effect::Edits(Burst::Typing), "type \"x\""),
            DoingInText::Backspace => {
                self.act(Effect::Edits(Burst::Deleting), "press key backspace")
            }
            DoingInText::DeleteWord => self.act(
                Effect::Edits(Burst::Deleting),
                "press keys for delete word backward",
            ),
            DoingInText::Return => {
                self.step_ends();
                self.act(Effect::Edits(Burst::Typing), "press key return")
            }
            DoingInText::SelectMore => {
                let way = if choice.is_multiple_of(2) {
                    "up"
                } else {
                    "down"
                };
                self.act(
                    Effect::Moves,
                    &format!("press keys for extend selection {way}"),
                )
            }
            DoingInText::ChangeBlocks => {
                let change = BLOCK_CHANGES[choice % BLOCK_CHANGES.len()];
                self.act(Effect::EditsAlone, &format!("press keys for {change}"))
            }
            DoingInText::DeleteAcrossBlocks => self.delete_across_blocks(choice),
            DoingInText::CorrectWord => self.correct_word(choice),
            DoingInText::ChangeNothingBeforeRedo => self.change_nothing_before_redo(choice),
            DoingInText::DeleteLettersTypedWithPauses => self.delete_letters_typed_with_pauses(),
            DoingInText::DeleteAllBeforeANewBlock => self.delete_all_before_a_new_block(),
            DoingInText::Compose => self.compose(choice),
            DoingInText::MoveCaret => {
                let movement = CARET_MOVES[choice % CARET_MOVES.len()];
                self.act(Effect::Moves, &format!("press keys for {movement}"))
            }
        }
    }

    pub(super) fn give_text_the_focus(&mut self) -> Result<bool, String> {
        if self.app().notes().is_empty() {
            return Ok(false);
        }
        if self.text_lost_the_focus {
            self.point(Pointer::Click, 0)?;
        }
        Ok(true)
    }

    pub(super) fn type_word(&mut self) -> Result<(), String> {
        self.words_typed += 1;
        let word = format!("t{}.", self.words_typed);
        self.act(Effect::Edits(Burst::Typing), "type \" \"")?;
        if self.typing_ms >= TYPING_THAT_ENDS_AT_THE_NEXT_WORD_MS {
            self.step_ends();
        }
        self.act(Effect::Edits(Burst::Typing), &format!("type \"{word}\""))?;
        if self.loaded_text_holds(&word) {
            Ok(())
        } else {
            Err(format!(
                "\"{word}\" was typed, but no loaded block holds it"
            ))
        }
    }

    pub(super) fn type_words_for_ten_seconds(&mut self) -> Result<(), String> {
        for _ in 0..27 {
            self.type_word()?;
            self.wait(400)?;
        }
        Ok(())
    }

    pub(super) fn delete_across_blocks(&mut self, choice: usize) -> Result<(), String> {
        let (up, lines) = (choice % 40, 2 + choice / 40 % 20);
        if up > 0 {
            self.act(
                Effect::Moves,
                &format!("repeat {up} times, press keys for move up"),
            )?;
        }
        self.act(
            Effect::Moves,
            &format!("repeat {lines} times, press keys for extend selection down"),
        )?;
        self.act(
            Effect::Edits(Burst::Deleting),
            "press keys for delete backward",
        )
    }

    pub(super) fn word_at_caret(&self) -> Option<(InputRange, String)> {
        let app = self.app();
        let head = host_contract::TextInputDocument::selection(app).head;
        let before = InputRange {
            start: InputOffset(0),
            end: head,
        };
        let text = app.text_in_range(before);
        let text = text.trim_end_matches(' ');
        let word = text.rsplit([' ', '\n']).next().unwrap_or_default();
        (!word.is_empty()).then(|| {
            let range = InputRange {
                start: InputOffset(text.len() - word.len()),
                end: InputOffset(text.len()),
            };
            (range, word.to_owned())
        })
    }

    pub(super) fn correct_word(&mut self, choice: usize) -> Result<(), String> {
        let Some((range, word)) = self.word_at_caret() else {
            return Ok(());
        };
        let corrected = if choice.is_multiple_of(2) {
            "corrected".to_owned()
        } else {
            format!("{word}s")
        };
        self.act(Effect::EditsAlone, &replacing(range, &corrected))
    }

    pub(super) fn change_nothing_before_redo(&mut self, choice: usize) -> Result<(), String> {
        if !self.press(Press::Undo)? || self.app().selection().is_none() || self.selects_text() {
            return Ok(());
        }
        let redo_count = self.redo_count;
        let undone = self.content()?;
        match choice % 3 {
            0 => {
                if let Some((range, word)) = self.word_at_caret() {
                    self.act(Effect::EditsAlone, &replacing(range, &word))?;
                }
            }
            1 => {
                self.act(Effect::Edits(Burst::Typing), "type \"x\"")?;
                self.act(Effect::Edits(Burst::Deleting), "press key backspace")?;
            }
            _ => {
                self.input("input method composes \"ni\"")?;
                self.act(Effect::EditsAlone, "input method composes \"\"")?;
            }
        }
        if self.content()? == undone {
            self.redo_count = redo_count;
        }
        self.press(Press::Redo).map(|_| ())
    }

    pub(super) fn delete_letters_typed_with_pauses(&mut self) -> Result<(), String> {
        for letter in ["k", "q"] {
            self.act(Effect::Edits(Burst::Typing), &format!("type \"{letter}\""))?;
            self.wait(PAUSE_THAT_ENDS_A_STEP_MS)?;
        }
        let all_but_the_last = self.content()?;
        self.act(Effect::Edits(Burst::Typing), "type \"z\"")?;
        self.wait(PAUSE_THAT_ENDS_A_STEP_MS)?;
        for _ in 0..3 {
            self.input("press key backspace")?;
        }
        let deleted = self.content()?;
        self.timeline.start_at(deleted);
        self.follow(Effect::Edits(Burst::Deleting), true)?;
        self.press(Press::Undo)?;
        let held = self.content()?;
        if !held.reads_the_same(&all_but_the_last) {
            let difference = all_but_the_last.difference_from(&held);
            return Err(format!(
                "Undo did not bring back the deleted letters but the last: {difference}"
            ));
        }
        Ok(())
    }

    pub(super) fn delete_all_before_a_new_block(&mut self) -> Result<(), String> {
        self.act(Effect::Moves, "press keys for move to note end")?;
        self.add_block()?;
        for keys in KEYS_THAT_SELECT_ALL_BEFORE_THE_BLOCK {
            self.act(Effect::Moves, keys)?;
        }
        self.act(Effect::Moves, "press keys for extend selection right")?;
        self.act(
            Effect::Edits(Burst::Deleting),
            "press keys for delete backward",
        )?;
        self.act(Effect::Edits(Burst::Deleting), "press key backspace")?;
        self.act(Effect::Moves, "press keys for move down")?;
        self.press(Press::Undo).map(|_| ())
    }

    pub(super) fn add_block(&mut self) -> Result<(), String> {
        self.step_ends();
        self.act(Effect::Edits(Burst::Typing), "press key return")?;
        self.type_word()?;
        self.wait(PAUSE_THAT_ENDS_A_STEP_MS)
    }

    pub(super) fn compose(&mut self, choice: usize) -> Result<(), String> {
        self.input("input method composes \"n\"")?;
        if choice.is_multiple_of(2) {
            self.input("wait 700 ms")?;
        }
        self.input("input method composes \"ni\"")?;
        let ends = if (choice / 2).is_multiple_of(2) {
            "input method commits \"né\""
        } else {
            "input method ends composing"
        };
        self.act(Effect::EditsAlone, ends)
    }
}

fn replacing(range: InputRange, text: &str) -> String {
    let (start, end) = (range.start.0, range.end.0);
    format!("input method replaces {start} to {end} with {text:?}")
}
