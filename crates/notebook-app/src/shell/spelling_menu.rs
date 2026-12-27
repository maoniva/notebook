use std::ops::Range;

use geometry::{Point, Vector};
use host_contract::{
    HostEvent, HostEventKind, HostRequest, HostTime, KeyState, PointerPhase, RequestId,
    ScrollDelta, ServiceRequest, ServiceResult,
};
use interface_kit::{ControlId, MenuContent, MenuFrom, MenuItem, MenuOpenedBy, MenuShown};
use notebook_editor::{Action, CaretAfterReplacements, Replacement, TextRange};
use notebook_model::{BlockId, TextOffset, TextPosition, TextSelection};

use super::NotebookShell;
use crate::carried_over_words::carried_over;
use crate::settings::MOST_SPELLINGS_SUGGESTED;

const SPELLING_MENU: ControlId = ControlId::new("spelling menu", 0);

/// An item of the menu a right-click on a misspelled word opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpellingMenuItem {
    /// The suggestion at this place, best first.
    Suggestion(usize),
    /// No Suggestions, which cannot be chosen.
    NoSuggestions,
    /// Learn Spelling.
    LearnSpelling,
    /// Ignore Spelling.
    IgnoreSpelling,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct RightClickedWord {
    block: BlockId,
    word: Range<usize>,
    line: usize,
}

#[derive(Clone, Debug)]
pub(super) struct SpellingMenu {
    right_clicked: RightClickedWord,
    block_text: String,
    stage: SpellingMenuStage,
}

#[derive(Clone, Debug)]
enum SpellingMenuStage {
    AwaitsSuggestions(RequestId),
    Open {
        suggestions: Vec<String>,
        shown: MenuShown<SpellingMenuItem>,
    },
}

impl NotebookShell {
    pub(super) fn underlined_word_at(&self, point: Point) -> Option<RightClickedWord> {
        if !self.checker_finds_and_replaces() {
            return None;
        }
        let placing = self.placing_caret()?;
        let block = placing.block_at(placing.notebook_y(point))?.block;
        self.underlined_words(block).into_iter().find_map(|word| {
            let line = placing
                .text_rects(block, &word)
                .iter()
                .position(|rect| rect.contains(point))?;
            Some(RightClickedWord { block, word, line })
        })
    }

    pub(super) fn select_misspelled_word(
        &mut self,
        right_clicked: RightClickedWord,
        time: HostTime,
    ) -> bool {
        self.end_composition_for_own_change();
        let RightClickedWord { block, word, .. } = &right_clicked;
        let Some((selection, block_text)) = self.loaded_block(*block).and_then(|loaded| {
            let text = loaded.text();
            Some((selection_of(*block, text, word)?, text.to_owned()))
        }) else {
            return false;
        };
        self.pointer_selecting.forget_clicks();
        self.apply_action(Action::SelectMisspelledWord(selection), time);
        let id = self.ask_for_service(ServiceRequest::SuggestSpellings {
            text: block_text.clone(),
            word: word.clone(),
        });
        self.spelling.menu = Some(SpellingMenu {
            right_clicked,
            block_text,
            stage: SpellingMenuStage::AwaitsSuggestions(id),
        });
        true
    }

    /// Drops the suggestions waited for when `event` presses a key or a button, scrolls, runs a command or takes the
    /// keyboard's focus from the window, before it is handled, so that their menu does not open over what the person has
    /// gone on to.
    pub fn drop_suggestions_awaited_at(&mut self, event: &HostEvent) {
        if goes_on_to_something_else(&event.kind) {
            self.drop_suggestions_awaited();
        }
    }

    pub(super) fn drop_suggestions_awaited(&mut self) {
        self.spelling
            .menu
            .take_if(|menu| matches!(menu.stage, SpellingMenuStage::AwaitsSuggestions(_)));
    }

    pub(super) const fn spelling_menu_holds_toolbar_back(&self) -> bool {
        self.spelling.menu.is_some()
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
        let RightClickedWord { block, word, line } = &menu.right_clicked;
        let Some(rect) = self
            .placing_caret()
            .and_then(|placing| placing.text_rects(*block, word).get(*line).copied())
        else {
            return true;
        };
        let shown = MenuShown {
            content: MenuContent {
                id: SPELLING_MENU,
                label: menu.block_text[word.clone()].to_owned(),
                items: menu_items(&suggestions),
            },
            from: MenuFrom::Control(rect),
            opened_by: MenuOpenedBy::Release,
        };
        menu.stage = SpellingMenuStage::Open { suggestions, shown };
        self.spelling.menu = Some(menu);
        self.requests.push(HostRequest::Frame);
        true
    }

    /// The menu open on a misspelled word, if one is.
    #[must_use]
    pub fn opened_spelling_menu(&self) -> Option<&MenuShown<SpellingMenuItem>> {
        match &self.spelling.menu.as_ref()?.stage {
            SpellingMenuStage::Open { shown, .. } => Some(shown),
            SpellingMenuStage::AwaitsSuggestions(_) => None,
        }
    }

    /// Closes the menu on a misspelled word, or drops the suggestions it waits for.
    pub fn forget_spelling_menu(&mut self) {
        if let Some(menu) = self.spelling.menu.take()
            && matches!(menu.stage, SpellingMenuStage::Open { .. })
        {
            self.requests.push(HostRequest::Frame);
        }
    }

    pub(super) fn follow_text_under_spelling_menu(&mut self) {
        let Some(menu) = self.spelling.menu.as_ref() else {
            return;
        };
        let text = self
            .loaded_block(menu.right_clicked.block)
            .map(notebook_model::Block::text);
        if text == Some(menu.block_text.as_str()) {
            return;
        }
        let word = &menu.right_clicked.word;
        let carried = text
            .filter(|_| matches!(menu.stage, SpellingMenuStage::Open { .. }))
            .and_then(|text| {
                let word =
                    carried_over(std::slice::from_ref(word), &menu.block_text, text).pop()?;
                Some((word, text.to_owned()))
            });
        match (carried, self.spelling.menu.as_mut()) {
            (Some((word, text)), Some(menu)) => {
                menu.right_clicked.word = word;
                menu.block_text = text;
            }
            _ => self.forget_spelling_menu(),
        }
    }

    pub(super) fn select_word_carried_under_spelling_menu(&mut self, time: HostTime) {
        let Some(menu) = self.spelling.menu.as_ref() else {
            return;
        };
        let RightClickedWord { block, word, .. } = &menu.right_clicked;
        let carried = selection_of(*block, &menu.block_text, word);
        if let Some(carried) = carried
            && self.model.text_selection() != Some(carried)
        {
            self.select_with_spelling_menu_kept(carried, time);
        }
    }

    fn select_with_spelling_menu_kept(&mut self, word: TextSelection, time: HostTime) {
        let menu = self.spelling.menu.take();
        self.apply_action(Action::SelectMisspelledWord(word), time);
        self.spelling.menu = menu;
    }

    /// Carries out the item chosen in the menu on a misspelled word, which closes it.
    pub fn choose_in_spelling_menu(&mut self, item: SpellingMenuItem) {
        let Some(menu) = self.spelling.menu.take() else {
            return;
        };
        self.requests.push(HostRequest::Frame);
        let RightClickedWord { block, word, .. } = menu.right_clicked;
        let written = menu.block_text[word.clone()].to_owned();
        match item {
            SpellingMenuItem::Suggestion(place) => {
                let SpellingMenuStage::Open { suggestions, .. } = menu.stage else {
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

fn menu_items(suggestions: &[String]) -> Vec<MenuItem<SpellingMenuItem>> {
    let mut items: Vec<_> = suggestions
        .iter()
        .enumerate()
        .map(|(place, spelling)| MenuItem::item(SpellingMenuItem::Suggestion(place), spelling))
        .collect();
    if items.is_empty() {
        items
            .push(MenuItem::item(SpellingMenuItem::NoSuggestions, "No Suggestions").enabled(false));
    }
    items.extend([
        MenuItem::Section,
        MenuItem::item(SpellingMenuItem::LearnSpelling, "Learn Spelling"),
        MenuItem::item(SpellingMenuItem::IgnoreSpelling, "Ignore Spelling"),
    ]);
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
