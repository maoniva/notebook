use std::ops::Range;

use geometry::{Point, Rect, Vector};
use host_contract::{
    HostEvent, HostEventKind, HostRequest, HostTime, KeyState, PointerPhase, RequestId,
    ScrollDelta, ServiceRequest, ServiceResult,
};
use interface_kit::{ControlId, MenuContent, MenuFrom, MenuItem, MenuOpenedBy, MenuShown};
use notebook_editor::{Action, CaretAfterReplacements, Replacement, TextRange, carried_over};
use notebook_model::{BlockId, TextOffset, TextPosition, TextSelection};

use super::NotebookShell;
use super::context_menu::SpellingChoices;
use crate::settings::{MOST_SPELLINGS_SUGGESTED, WAIT_FOR_THE_KEYBOARD_TO_STAND_STILL};

const SPELLING_MENU: ControlId = ControlId::new("spelling menu", 0);

/// A choice for a misspelled word, which leads the context menu of a right-click on it and is the menu of a finger's
/// tap on one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpellingMenuItem {
    /// The suggestion at this place, best first.
    Suggestion(usize),
    /// No Suggestions, which cannot be chosen.
    NoSuggestions,
    /// Learn Spelling, only where the platform's checker learns words.
    LearnSpelling,
    /// Ignore Spelling, or Ignore with a finger.
    IgnoreSpelling,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct PressedWord {
    block: BlockId,
    word: Range<usize>,
    line: usize,
}

#[derive(Clone, Debug)]
pub(super) struct SpellingMenu {
    pressed: PressedWord,
    block_text: String,
    selected_backward: bool,
    stage: SpellingMenuStage,
}

#[derive(Clone, Debug)]
enum SpellingMenuStage {
    AwaitsSuggestions(RequestId),
    AwaitsOpening {
        suggestions: Vec<String>,
    },
    LeadsContextMenu {
        suggestions: Vec<String>,
    },
    Open {
        suggestions: Vec<String>,
        shown: MenuShown<SpellingMenuItem>,
    },
}

impl PressedWord {
    pub(super) const fn block(&self) -> BlockId {
        self.block
    }

    pub(super) fn is_one_of(&self, words: &[Range<usize>]) -> bool {
        words.contains(&self.word)
    }

    pub(super) fn carried_over(self, before: &str, after: &str) -> Option<Self> {
        let word = carried_over(std::slice::from_ref(&self.word), before, after).pop()?;
        Some(Self { word, ..self })
    }
}

impl NotebookShell {
    pub(super) fn underlined_word_at(&self, point: Point) -> Option<PressedWord> {
        if !self.checker_finds_and_replaces() {
            return None;
        }
        self.misspelled_word_at(point, |block| self.underlined_words(block))
    }

    pub(super) fn misspelled_word_at(
        &self,
        point: Point,
        words_of: impl FnOnce(BlockId) -> Vec<Range<usize>>,
    ) -> Option<PressedWord> {
        let placing = self.placing_caret()?;
        let block = placing.block_at(placing.notebook_y(point))?.block;
        words_of(block).into_iter().find_map(|word| {
            let line = placing
                .text_rects(block, &word)
                .iter()
                .position(|rect| rect.contains(point))?;
            Some(PressedWord { block, word, line })
        })
    }

    pub(super) fn select_misspelled_word(&mut self, pressed: PressedWord, time: HostTime) -> bool {
        self.end_composition_for_own_change();
        let PressedWord { block, word, .. } = &pressed;
        let Some(selection) = self
            .loaded_block(*block)
            .and_then(|loaded| selection_of(*block, loaded.text(), word))
        else {
            return false;
        };
        self.pointer_selecting.forget_clicks();
        self.apply_action(Action::SelectMisspelledWord(selection), time);
        self.ask_for_spellings_of(pressed);
        true
    }

    pub(super) fn ask_for_spellings_of(&mut self, pressed: PressedWord) {
        let PressedWord { block, word, .. } = &pressed;
        let Some(block_text) = self
            .loaded_block(*block)
            .map(|loaded| loaded.text().to_owned())
        else {
            return;
        };
        let id = self.ask_for_service(ServiceRequest::SuggestSpellings {
            text: block_text.clone(),
            word: word.clone(),
        });
        let backward = selection_of(*block, &block_text, word).map(turned_round);
        let selected_backward = backward.is_some() && self.model.text_selection() == backward;
        self.spelling.menu = Some(SpellingMenu {
            pressed,
            block_text,
            selected_backward,
            stage: SpellingMenuStage::AwaitsSuggestions(id),
        });
    }

    pub(super) fn is_selected(&self, pressed: &PressedWord) -> bool {
        let word = self
            .loaded_block(pressed.block)
            .and_then(|block| selection_of(pressed.block, block.text(), &pressed.word));
        word.is_some_and(|word| {
            self.model
                .text_selection()
                .is_some_and(|selection| selection == word || selection == turned_round(word))
        })
    }

    /// Drops the context menu or the menu on a misspelled word waited for when `event` presses a key or a button, scrolls, runs a command
    /// or takes the keyboard's focus from the window, before it is handled, so that it does not open over what the
    /// person has gone on to.
    pub fn drop_menu_awaited_at(&mut self, event: &HostEvent) {
        if goes_on_to_something_else(&event.kind) {
            self.drop_menu_awaited();
        }
    }

    pub(super) fn drop_menu_awaited_at_a_scroll(&mut self) {
        if self.wakes.spelling_menu.is_none() {
            self.drop_menu_awaited();
        }
    }

    pub(super) fn put_spelling_menu_off_for_the_keyboard(&mut self, time: HostTime) {
        let Some(menu) = self.spelling.menu.as_mut() else {
            return;
        };
        self.wakes.spelling_menu = Some(time);
        if let SpellingMenuStage::Open { suggestions, .. } = &mut menu.stage {
            menu.stage = SpellingMenuStage::AwaitsOpening {
                suggestions: std::mem::take(suggestions),
            };
            self.requests.push(HostRequest::Frame);
        }
    }

    pub(super) fn hold_spelling_menu_while_the_keyboard_moves(&mut self, time: HostTime) {
        if self.wakes.spelling_menu.is_some() {
            self.wakes.spelling_menu =
                Some(HostTime(time.0 + WAIT_FOR_THE_KEYBOARD_TO_STAND_STILL));
        }
    }

    pub(super) fn open_spelling_menu_if_due(&mut self, time: HostTime) -> bool {
        self.wakes.spelling_menu_is_due(time) && self.open_spelling_menu()
    }

    fn drop_menu_awaited(&mut self) {
        self.wakes.spelling_menu = None;
        self.drop_context_menu_awaited();
        self.spelling.menu.take_if(|menu| {
            !matches!(
                menu.stage,
                SpellingMenuStage::Open { .. } | SpellingMenuStage::LeadsContextMenu { .. }
            )
        });
    }

    pub(super) fn awaits_suggested_spellings(&self) -> bool {
        self.spelling
            .menu
            .as_ref()
            .is_some_and(|menu| matches!(menu.stage, SpellingMenuStage::AwaitsSuggestions(_)))
    }

    pub(super) fn take_suggested_spellings(
        &mut self,
        id: RequestId,
        result: &ServiceResult,
    ) -> bool {
        let Some(mut menu) = self.spelling.menu.take_if(
            |menu| matches!(menu.stage, SpellingMenuStage::AwaitsSuggestions(asked) if asked == id),
        ) else {
            return false;
        };
        let suggestions: Vec<String> = match result {
            ServiceResult::SpellingsSuggested(spellings) => spellings
                .iter()
                .take(MOST_SPELLINGS_SUGGESTED)
                .cloned()
                .collect(),
            _ => Vec::new(),
        };
        menu.stage = SpellingMenuStage::AwaitsOpening { suggestions };
        self.spelling.menu = Some(menu);
        if self.context_menu.is_some() {
            self.open_context_menu_once_answered();
        } else if self.wakes.spelling_menu.is_none() {
            self.open_spelling_menu();
        }
        true
    }

    pub(super) fn take_spelling_choices_into_context_menu(&mut self) -> Option<SpellingChoices> {
        let (choices, suggestions) = self.spelling_choices()?;
        self.spelling.menu.as_mut()?.stage = SpellingMenuStage::LeadsContextMenu { suggestions };
        Some(choices)
    }

    fn open_spelling_menu(&mut self) -> bool {
        if self.awaits_suggested_spellings() {
            return false;
        }
        let Some((choices, suggestions)) = self.spelling_choices() else {
            self.drop_menu_awaited();
            return false;
        };
        let shown = MenuShown {
            content: MenuContent {
                id: SPELLING_MENU,
                label: choices.word,
                items: choices.items,
            },
            from: MenuFrom::Text(choices.word_rect),
            opened_by: MenuOpenedBy::Release,
        };
        if let Some(menu) = self.spelling.menu.as_mut() {
            menu.stage = SpellingMenuStage::Open { suggestions, shown };
        }
        self.requests.push(HostRequest::Frame);
        true
    }

    fn spelling_choices(&self) -> Option<(SpellingChoices, Vec<String>)> {
        let menu = self.spelling.menu.as_ref()?;
        let SpellingMenuStage::AwaitsOpening { suggestions } = &menu.stage else {
            return None;
        };
        let choices = SpellingChoices {
            word: menu.block_text[menu.pressed.word.clone()].to_owned(),
            word_rect: self.rect_of_pressed_word(&menu.pressed)?,
            items: menu_items(suggestions, self.checker_finds_and_replaces()),
        };
        Some((choices, suggestions.clone()))
    }

    fn rect_of_pressed_word(&self, pressed: &PressedWord) -> Option<Rect> {
        self.placing_caret()?
            .text_rects(pressed.block, &pressed.word)
            .get(pressed.line)
            .copied()
    }

    /// The menu a finger's tap opened on a misspelled word, if one is.
    #[must_use]
    pub fn opened_spelling_menu(&self) -> Option<&MenuShown<SpellingMenuItem>> {
        match &self.spelling.menu.as_ref()?.stage {
            SpellingMenuStage::Open { shown, .. } => Some(shown),
            SpellingMenuStage::AwaitsSuggestions(_)
            | SpellingMenuStage::AwaitsOpening { .. }
            | SpellingMenuStage::LeadsContextMenu { .. } => None,
        }
    }

    /// Closes the menu on a misspelled word, or drops the one waited for, whether it waits for its suggestions or for
    /// the keyboard.
    pub fn forget_spelling_menu(&mut self) {
        if let Some(menu) = self.spelling.menu.take() {
            self.wakes.spelling_menu = None;
            if matches!(menu.stage, SpellingMenuStage::Open { .. }) {
                self.requests.push(HostRequest::Frame);
            }
        }
    }

    pub(super) fn follow_text_under_spelling_menu(&mut self) {
        let Some(menu) = self.spelling.menu.as_ref() else {
            return;
        };
        let text = self
            .loaded_block(menu.pressed.block)
            .map(notebook_model::Block::text);
        if text == Some(menu.block_text.as_str()) {
            return;
        }
        let carried = text
            .filter(|_| !matches!(menu.stage, SpellingMenuStage::AwaitsSuggestions(_)))
            .and_then(|text| {
                let pressed = menu.pressed.clone().carried_over(&menu.block_text, text)?;
                Some((pressed, text.to_owned()))
            });
        match (carried, self.spelling.menu.as_mut()) {
            (Some((pressed, text)), Some(menu)) => {
                menu.pressed = pressed;
                menu.block_text = text;
            }
            _ => self.forget_menus_over_text(),
        }
    }

    pub(super) fn select_word_carried_under_spelling_menu(&mut self, time: HostTime) {
        let Some(menu) = self.spelling.menu.as_ref() else {
            return;
        };
        let PressedWord { block, word, .. } = &menu.pressed;
        let carried = selection_of(*block, &menu.block_text, word).map(|word| {
            if menu.selected_backward {
                turned_round(word)
            } else {
                word
            }
        });
        if let Some(carried) = carried
            && self.model.text_selection() != Some(carried)
        {
            self.select_with_spelling_menu_kept(carried, time);
        }
    }

    fn select_with_spelling_menu_kept(&mut self, word: TextSelection, time: HostTime) {
        let menus = (self.context_menu.take(), self.spelling.menu.take());
        let toolbar_held_back = self.toolbar_is_held_back_over_selection();
        self.apply_action(Action::SelectMisspelledWord(word), time);
        if toolbar_held_back {
            self.hold_toolbar_back_over_selection();
        }
        (self.context_menu, self.spelling.menu) = menus;
    }

    /// Carries out the choice made for a misspelled word, whose menu closes.
    pub fn choose_in_spelling_menu(&mut self, item: SpellingMenuItem) {
        let Some(menu) = self.spelling.menu.take() else {
            return;
        };
        self.requests.push(HostRequest::Frame);
        let PressedWord { block, word, .. } = menu.pressed;
        let written = menu.block_text[word.clone()].to_owned();
        match item {
            SpellingMenuItem::Suggestion(place) => {
                let (SpellingMenuStage::Open { suggestions, .. }
                | SpellingMenuStage::LeadsContextMenu { suggestions }) = menu.stage
                else {
                    return;
                };
                let selection = selection_of(block, &menu.block_text, &word);
                if let (Some(selection), Some(text)) =
                    (selection, suggestions.into_iter().nth(place))
                {
                    let over = TextRange {
                        start: selection.anchor,
                        end: selection.head,
                    };
                    let time = self.last_event_time;
                    let replacement = Action::MakeReplacements {
                        replacements: vec![Replacement { over, text }],
                        caret: CaretAfterReplacements::AfterNewText,
                        known_to_text_input: false,
                    };
                    self.apply_action(replacement, time);
                }
            }
            SpellingMenuItem::NoSuggestions => {}
            SpellingMenuItem::LearnSpelling => {
                self.let_go_of_misspelled(&written);
                self.ask_for_service(ServiceRequest::LearnSpelling { word: written });
            }
            SpellingMenuItem::IgnoreSpelling => {
                let time = self.wall_time(self.last_event_time);
                self.library.ignore_word(&written, time);
                self.drop_underlines_of_ignored_words();
                self.ask_for_the_save_wake();
            }
        }
    }
}

fn menu_items(suggestions: &[String], learns_words: bool) -> Vec<MenuItem<SpellingMenuItem>> {
    let mut items: Vec<_> = suggestions
        .iter()
        .enumerate()
        .map(|(place, spelling)| MenuItem::item(SpellingMenuItem::Suggestion(place), spelling))
        .collect();
    if items.is_empty() {
        items
            .push(MenuItem::item(SpellingMenuItem::NoSuggestions, "No Suggestions").enabled(false));
    }
    items.push(MenuItem::Section);
    if learns_words {
        items.extend([
            MenuItem::item(SpellingMenuItem::LearnSpelling, "Learn Spelling"),
            MenuItem::item(SpellingMenuItem::IgnoreSpelling, "Ignore Spelling"),
        ]);
    } else {
        items.push(MenuItem::item(SpellingMenuItem::IgnoreSpelling, "Ignore"));
    }
    items
}

fn selection_of(block: BlockId, text: &str, word: &Range<usize>) -> Option<TextSelection> {
    let position = |offset| {
        Some(TextPosition::new(
            block,
            TextOffset::new(text, offset).ok()?,
        ))
    };
    Some(TextSelection {
        anchor: position(word.start)?,
        head: position(word.end)?,
    })
}

const fn turned_round(selection: TextSelection) -> TextSelection {
    TextSelection {
        anchor: selection.head,
        head: selection.anchor,
    }
}

fn goes_on_to_something_else(kind: &HostEventKind) -> bool {
    match kind {
        HostEventKind::Key(key) => key.state == KeyState::Pressed,
        HostEventKind::Pointer(pointer) => pointer.phase == PointerPhase::Down,
        HostEventKind::Scroll(scroll) => {
            let (ScrollDelta::Lines(by) | ScrollDelta::Pixels(by)) = scroll.delta;
            by != Vector::new(0.0, 0.0)
        }
        HostEventKind::WindowFocus(focused) => !focused,
        HostEventKind::TextCommand(_) | HostEventKind::MenuBarItemChosen { .. } => true,
        _ => false,
    }
}
