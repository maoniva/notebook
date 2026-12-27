use std::ops::Range;

use geometry::Point;
use host_contract::{EventOutcome, HostTime, PointerEvent, PointerId, PointerKind, PointerPhase};
use notebook_editor::Composition;
use notebook_model::BlockId;

use super::NotebookShell;
use super::spelling_menu::PressedWord;
use crate::settings::{LONGEST_WAIT_FOR_THE_KEYBOARD_TO_RISE, MOST_A_TAP_MOVES};

/// A finger that touched down on a misspelled word, and may be tapping it.
#[derive(Clone, Debug, PartialEq)]
pub struct FingerOnMisspelledWord {
    pointer: PointerId,
    word: PressedWord,
    block_text: String,
    down_at: Point,
}

impl NotebookShell {
    pub(super) fn misspelled_word_to_tap_at(&self, point: Point) -> Option<PressedWord> {
        if !self.taps_open_spelling_menu() {
            return None;
        }
        self.misspelled_word_at(point, |block| {
            self.misspelled_words_outside_composition(block)
        })
        .filter(|word| !self.is_selected(word))
    }

    pub(super) fn tap_on_misspelled_word_takes_pointer(
        &mut self,
        pointer: &PointerEvent,
        time: HostTime,
    ) -> Option<EventOutcome> {
        if pointer.kind != PointerKind::Finger {
            return None;
        }
        if pointer.phase == PointerPhase::Down {
            self.spelling.finger_on_word = self
                .misspelled_word_to_tap_at(pointer.position)
                .filter(|_| self.spelling.finger_on_word.is_none())
                .and_then(|word| {
                    Some(FingerOnMisspelledWord {
                        pointer: pointer.pointer,
                        block_text: self.loaded_block(word.block())?.text().to_owned(),
                        word,
                        down_at: pointer.position,
                    })
                });
            return self
                .spelling
                .finger_on_word
                .as_ref()
                .map(|_| EventOutcome::Handled);
        }
        let finger = self
            .spelling
            .finger_on_word
            .take_if(|finger| finger.pointer == pointer.pointer)?;
        if finger.down_at.distance_to(pointer.position) > MOST_A_TAP_MOVES {
            return None;
        }
        match pointer.phase {
            PointerPhase::Up => {
                let word = self.tapped_word_now(finger)?;
                self.open_spelling_menu_for_tap(word, time);
                Some(EventOutcome::Handled)
            }
            PointerPhase::Down | PointerPhase::Enter | PointerPhase::Move => {
                self.spelling.finger_on_word = Some(finger);
                None
            }
            PointerPhase::Cancel | PointerPhase::Leave => None,
        }
    }

    fn misspelled_words_outside_composition(&self, block: BlockId) -> Vec<Range<usize>> {
        if self.model.composition().map(Composition::block) == Some(block) {
            return Vec::new();
        }
        self.misspelled_words_of(block)
    }

    fn tapped_word_now(&self, finger: FingerOnMisspelledWord) -> Option<PressedWord> {
        let block = finger.word.block();
        let word = finger
            .word
            .carried_over(&finger.block_text, self.loaded_block(block)?.text())?;
        let misspelled = word.is_one_of(&self.misspelled_words_outside_composition(block));
        (misspelled && !self.is_selected(&word)).then_some(word)
    }

    fn open_spelling_menu_for_tap(&mut self, word: PressedWord, time: HostTime) {
        let keyboard_was_up = self.keyboard_is_up();
        if !self.select_misspelled_word(word, time) {
            return;
        }
        self.wakes.spelling_menu =
            (!keyboard_was_up).then(|| HostTime(time.0 + LONGEST_WAIT_FOR_THE_KEYBOARD_TO_RISE));
        self.raise_keyboard();
    }
}
