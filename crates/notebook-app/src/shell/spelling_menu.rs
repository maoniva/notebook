use std::ops::Range;

use geometry::{Point, Vector};
use host_contract::{
    HostEvent, HostEventKind, HostRequest, HostState, HostTime, Key, KeyState, Menus, NamedKey,
    PointerPhase, RequestId, ScrollDelta, ServiceRequest, ServiceResult,
};
use interface_kit::{ControlId, MenuContent, MenuFrom, MenuItem, MenuOpenedBy, MenuShown, Theme};
use notebook_drawing::NotesShift;
use notebook_editor::{Action, CaretAfterReplacements, Replacement, TextRange, carried_over};
use notebook_model::{BlockId, Selection, TextOffset, TextPosition, TextSelection};
use notebook_toolbar::{SpellingBar, ToolbarPlacement};

use super::NotebookShell;
use super::toolbar::{BarToPlace, toolbar_width};
use crate::settings::{MOST_SPELLINGS_SUGGESTED, WAIT_FOR_THE_KEYBOARD_TO_STAND_STILL};

const SPELLING_MENU: ControlId = ControlId::new("spelling menu", 0);

/// An item of the menu a right-click on a misspelled word opens, or a finger's tap on one.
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
    right_clicked_at: Option<Point>,
    block: BlockId,
    word: Range<usize>,
    line: usize,
}

#[derive(Clone, Debug)]
pub(super) struct SpellingMenu {
    pressed: PressedWord,
    block_text: String,
    stage: SpellingMenuStage,
}

#[derive(Clone, Debug)]
enum SpellingMenuStage {
    AwaitsSuggestions(RequestId),
    AwaitsKeyboard {
        suggestions: Vec<String>,
    },
    Open {
        suggestions: Vec<String>,
        shown: OpenSpellingMenu,
    },
}

#[derive(Clone, Debug)]
enum OpenSpellingMenu {
    Menu(MenuShown<SpellingMenuItem>),
    Bar(Box<OpenSpellingBar>),
}

#[derive(Clone, Debug)]
struct OpenSpellingBar {
    bar: SpellingBar<SpellingMenuItem>,
    placement: ToolbarPlacement,
    placed: bool,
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

impl SpellingMenu {
    const fn open(&self) -> Option<&OpenSpellingMenu> {
        match &self.stage {
            SpellingMenuStage::Open { shown, .. } => Some(shown),
            SpellingMenuStage::AwaitsSuggestions(_) | SpellingMenuStage::AwaitsKeyboard { .. } => {
                None
            }
        }
    }
}

impl NotebookShell {
    pub(super) fn underlined_word_at(&self, point: Point) -> Option<PressedWord> {
        if !self.checker_finds_and_replaces() {
            return None;
        }
        let word = self.misspelled_word_at(point, |block| self.underlined_words(block))?;
        Some(PressedWord {
            right_clicked_at: Some(point),
            ..word
        })
    }

    fn platform_shows_menus(&self) -> bool {
        self.host_state_is(|host| host.abilities.menus == Menus::Platform)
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
            Some(PressedWord {
                right_clicked_at: None,
                block,
                word,
                line,
            })
        })
    }

    pub(super) fn select_misspelled_word(&mut self, pressed: PressedWord, time: HostTime) -> bool {
        self.end_composition_for_own_change();
        let PressedWord { block, word, .. } = &pressed;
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
            pressed,
            block_text,
            stage: SpellingMenuStage::AwaitsSuggestions(id),
        });
        true
    }

    pub(super) fn is_selected(&self, pressed: &PressedWord) -> bool {
        let word = self
            .loaded_block(pressed.block)
            .and_then(|block| selection_of(pressed.block, block.text(), &pressed.word));
        word.is_some() && self.model.text_selection() == word
    }

    /// Drops the menu waited for on a misspelled word when `event` presses a key or a button, scrolls, runs a command
    /// or takes the keyboard's focus from the window, before it is handled, so that it does not open over what the
    /// person has gone on to. A press of Tab closes the open bar of the word's spellings too.
    pub fn drop_spelling_menu_awaited_at(&mut self, event: &HostEvent) {
        if goes_on_to_something_else(&event.kind) {
            self.drop_spelling_menu_awaited();
        }
        if self.placed_spelling_bar().is_some() && presses_tab(&event.kind) {
            self.forget_spelling_menu();
        }
    }

    pub(super) fn drop_spelling_menu_awaited_at_a_scroll(&mut self) {
        if self.wakes.spelling_menu.is_none() {
            self.drop_spelling_menu_awaited();
        }
    }

    pub(super) fn put_spelling_menu_off_for_the_keyboard(&mut self, time: HostTime) {
        let Some(menu) = self.spelling.menu.as_mut() else {
            return;
        };
        self.wakes.spelling_menu = Some(time);
        if let SpellingMenuStage::Open { suggestions, .. } = &mut menu.stage {
            menu.stage = SpellingMenuStage::AwaitsKeyboard {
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

    fn drop_spelling_menu_awaited(&mut self) {
        self.wakes.spelling_menu = None;
        self.spelling
            .menu
            .take_if(|menu| !matches!(menu.stage, SpellingMenuStage::Open { .. }));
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
        menu.stage = SpellingMenuStage::AwaitsKeyboard { suggestions };
        self.spelling.menu = Some(menu);
        if self.wakes.spelling_menu.is_none() {
            self.open_spelling_menu();
        }
        true
    }

    fn open_spelling_menu(&mut self) -> bool {
        let Some(mut menu) = self
            .spelling
            .menu
            .take_if(|menu| matches!(menu.stage, SpellingMenuStage::AwaitsKeyboard { .. }))
        else {
            return false;
        };
        let SpellingMenuStage::AwaitsKeyboard { suggestions } = &mut menu.stage else {
            return false;
        };
        let suggestions = std::mem::take(suggestions);
        let PressedWord {
            block, word, line, ..
        } = &menu.pressed;
        let Some(rect) = self
            .placing_caret()
            .and_then(|placing| placing.text_rects(*block, word).get(*line).copied())
        else {
            return false;
        };
        let from = menu
            .pressed
            .right_clicked_at
            .filter(|_| self.platform_shows_menus())
            .map_or(MenuFrom::Text(rect), MenuFrom::Point);
        let content = MenuContent {
            id: SPELLING_MENU,
            label: menu.block_text[word.clone()].to_owned(),
            items: menu_items(&suggestions, self.checker_finds_and_replaces()),
        };
        let shown = match self.host_state.as_ref().map(|state| Theme::for_host(state)) {
            Some(theme) if self.taps_open_spelling_menu() => {
                OpenSpellingMenu::Bar(Box::new(OpenSpellingBar {
                    bar: SpellingBar::new(&mut self.fonts, theme, &content),
                    placement: ToolbarPlacement::default(),
                    placed: false,
                }))
            }
            _ => OpenSpellingMenu::Menu(MenuShown {
                content,
                from,
                opened_by: MenuOpenedBy::Release,
            }),
        };
        menu.stage = SpellingMenuStage::Open { suggestions, shown };
        self.spelling.menu = Some(menu);
        self.requests.push(HostRequest::Frame);
        true
    }

    /// The menu a right-click opened on a misspelled word, if one is open.
    #[must_use]
    pub fn opened_spelling_menu(&self) -> Option<&MenuShown<SpellingMenuItem>> {
        match self.spelling.menu.as_ref()?.open()? {
            OpenSpellingMenu::Menu(shown) => Some(shown),
            OpenSpellingMenu::Bar(_) => None,
        }
    }

    /// The bar a finger's tap opened on a misspelled word, if one is open and has a place beside the word.
    #[must_use]
    pub fn placed_spelling_bar(&self) -> Option<&SpellingBar<SpellingMenuItem>> {
        match self.spelling.menu.as_ref()?.open()? {
            OpenSpellingMenu::Bar(open) => open.placed.then_some(&open.bar),
            OpenSpellingMenu::Menu(_) => None,
        }
    }

    pub(super) fn place_spelling_bar_for_frame(&mut self, state: &HostState, shift: NotesShift) {
        let Some(mut menu) = self.spelling.menu.take() else {
            return;
        };
        let word = selection_of(menu.pressed.block, &menu.block_text, &menu.pressed.word);
        if let SpellingMenuStage::Open {
            shown: OpenSpellingMenu::Bar(open),
            ..
        } = &mut menu.stage
        {
            let OpenSpellingBar {
                bar,
                placement,
                placed,
            } = open.as_mut();
            bar.set_theme(Theme::for_host(state));
            bar.arrange_within(toolbar_width(state));
            let place = word.and_then(|word| {
                let selection = Selection::of_text(word);
                let size = bar.size();
                let beside = BarToPlace { selection, size };
                self.place_bar_beside(state, shift, &beside, placement)
            });
            *placed = place.is_some();
            if let Some(place) = place {
                bar.place_at(place.top_left, place.grows_from);
            }
        }
        self.spelling.menu = Some(menu);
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
            _ => self.forget_spelling_menu(),
        }
    }

    pub(super) fn select_word_carried_under_spelling_menu(&mut self, time: HostTime) {
        let Some(menu) = self.spelling.menu.as_ref() else {
            return;
        };
        let PressedWord { block, word, .. } = &menu.pressed;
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
        let PressedWord { block, word, .. } = menu.pressed;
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

fn presses_tab(kind: &HostEventKind) -> bool {
    matches!(kind, HostEventKind::Key(key)
        if key.state == KeyState::Pressed && key.key == Key::Named(NamedKey::Tab))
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
