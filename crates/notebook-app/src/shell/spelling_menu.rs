use std::ops::Range;

use geometry::Point;
use host_contract::{
    HostEvent, HostEventKind, HostRequest, HostTime, KeyState, PointerPhase, RequestId,
    ScrollerMotion, ServiceRequest, ServiceResult,
};
use interface_kit::{ControlId, MenuContent, MenuFrom, MenuItem, MenuOpenedBy, MenuShown};
use notebook_editor::{Action, TextRange};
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

/// A misspelled word as it was right-clicked, with the line of it that lay under the pointer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct WordUnderPointer {
    block: BlockId,
    word: Range<usize>,
    line: usize,
}

#[derive(Clone, Debug)]
pub(super) struct SpellingMenu {
    under_pointer: WordUnderPointer,
    block_text: String,
    stage: Stage,
}

#[derive(Clone, Debug)]
enum Stage {
    AwaitsSuggestions(RequestId),
    Open {
        suggestions: Vec<String>,
        shown: MenuShown<SpellingMenuItem>,
    },
}

impl NotebookShell {
    pub(super) fn underlined_word_at(&self, point: Point) -> Option<WordUnderPointer> {
        if !self.suggests_spellings() {
            return None;
        }
        let placing = self.placing_caret()?;
        let block = placing.block_at(placing.notebook_y(point))?.block;
        self.underlined_words(block).into_iter().find_map(|word| {
            let line = placing
                .text_rects(block, &word)
                .iter()
                .position(|rect| rect.contains(point))?;
            Some(WordUnderPointer { block, word, line })
        })
    }

    pub(super) fn select_misspelled_word(
        &mut self,
        under_pointer: WordUnderPointer,
        time: HostTime,
    ) {
        self.end_composition_for_own_change();
        let WordUnderPointer { block, word, .. } = &under_pointer;
        let Some((over, block_text)) = self.loaded_block(*block).and_then(|loaded| {
            let text = loaded.text();
            Some((text_range(*block, text, word)?, text.to_owned()))
        }) else {
            return;
        };
        self.pointer_selecting.forget_clicks();
        self.apply_action(
            Action::SelectMisspelledWord(TextSelection {
                anchor: over.start,
                head: over.end,
            }),
            time,
        );
        let id = self.ask_for_service(ServiceRequest::SuggestSpellings {
            text: block_text.clone(),
            word: word.clone(),
        });
        self.spelling.menu = Some(SpellingMenu {
            under_pointer,
            block_text,
            stage: Stage::AwaitsSuggestions(id),
        });
    }

    /// Drops the suggestions waited for when `event` presses a key or a button or scrolls, before it is handled, so
    /// that their menu does not open over what the person has gone on to.
    pub fn drop_suggestions_awaited_at(&mut self, event: &HostEvent) {
        if goes_on_to_something_else(&event.kind)
            && self
                .spelling
                .menu
                .as_ref()
                .is_some_and(|menu| matches!(menu.stage, Stage::AwaitsSuggestions(_)))
        {
            self.spelling.menu = None;
        }
    }

    pub(super) const fn spelling_menu_holds_toolbar_back(&self) -> bool {
        self.spelling.menu.is_some()
    }

    pub(super) fn take_suggested_spellings(
        &mut self,
        id: RequestId,
        result: &ServiceResult,
    ) -> bool {
        let Some(mut menu) = self
            .spelling
            .menu
            .take_if(|menu| matches!(menu.stage, Stage::AwaitsSuggestions(asked) if asked == id))
        else {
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
        let WordUnderPointer { block, word, line } = &menu.under_pointer;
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
        menu.stage = Stage::Open { suggestions, shown };
        self.spelling.menu = Some(menu);
        self.requests.push(HostRequest::Frame);
        true
    }

    /// The menu open on a misspelled word, if one is.
    #[must_use]
    pub fn opened_spelling_menu(&self) -> Option<&MenuShown<SpellingMenuItem>> {
        match &self.spelling.menu.as_ref()?.stage {
            Stage::Open { shown, .. } => Some(shown),
            Stage::AwaitsSuggestions(_) => None,
        }
    }

    /// Closes the menu on a misspelled word, or drops the suggestions it waits for.
    pub fn forget_spelling_menu(&mut self) {
        if let Some(menu) = self.spelling.menu.take()
            && matches!(menu.stage, Stage::Open { .. })
        {
            self.requests.push(HostRequest::Frame);
        }
    }

    pub(super) fn follow_text_under_spelling_menu(&mut self) {
        let Some(menu) = self.spelling.menu.as_ref() else {
            return;
        };
        let text = self
            .loaded_block(menu.under_pointer.block)
            .map(notebook_model::Block::text);
        if text == Some(menu.block_text.as_str()) {
            return;
        }
        let word = &menu.under_pointer.word;
        let carried = text
            .filter(|_| matches!(menu.stage, Stage::Open { .. }))
            .and_then(|text| {
                let word =
                    carried_over(std::slice::from_ref(word), &menu.block_text, text).pop()?;
                Some((word, text.to_owned()))
            });
        match (carried, self.spelling.menu.as_mut()) {
            (Some((word, text)), Some(menu)) => {
                menu.under_pointer.word = word;
                menu.block_text = text;
            }
            _ => self.forget_spelling_menu(),
        }
    }

    /// Carries out the item chosen in the menu on a misspelled word, which closes it.
    pub fn choose_in_spelling_menu(&mut self, item: SpellingMenuItem) {
        let Some(menu) = self.spelling.menu.take() else {
            return;
        };
        self.requests.push(HostRequest::Frame);
        let WordUnderPointer { block, word, .. } = menu.under_pointer;
        let written = menu.block_text[word.clone()].to_owned();
        match item {
            SpellingMenuItem::Suggestion(place) => {
                let Stage::Open { suggestions, .. } = menu.stage else {
                    return;
                };
                let over = text_range(block, &menu.block_text, &word);
                if let (Some(over), Some(text)) = (over, suggestions.into_iter().nth(place)) {
                    let time = self.last_event_time;
                    self.apply_action(Action::MakeReplacement { over, text }, time);
                }
            }
            SpellingMenuItem::NoSuggestions => {}
            SpellingMenuItem::LearnSpelling => {
                self.let_go_of_misspelled(&written);
                self.ask_for_service(ServiceRequest::LearnSpelling { word: written });
            }
            SpellingMenuItem::IgnoreSpelling => {
                self.let_go_of_misspelled(&written);
                self.ask_for_service(ServiceRequest::IgnoreSpelling { word: written });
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

fn text_range(block: BlockId, text: &str, word: &Range<usize>) -> Option<TextRange> {
    let position = |offset| {
        Some(TextPosition::new(
            block,
            TextOffset::new(text, offset).ok()?,
        ))
    };
    Some(TextRange {
        start: position(word.start)?,
        end: position(word.end)?,
    })
}

fn goes_on_to_something_else(kind: &HostEventKind) -> bool {
    match kind {
        HostEventKind::Key(key) => key.state == KeyState::Pressed,
        HostEventKind::Pointer(pointer) => pointer.phase == PointerPhase::Down,
        HostEventKind::ScrollerMoved { motion, .. } => matches!(
            motion,
            ScrollerMotion::Dragging | ScrollerMotion::Decelerating
        ),
        HostEventKind::Scroll(_)
        | HostEventKind::TextCommand(_)
        | HostEventKind::MenuBarItemChosen { .. } => true,
        _ => false,
    }
}
