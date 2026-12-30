use host_contract::{EventOutcome, HostEvent, HostRequest, HostState, KeyEvent};
use interface_kit::Theme;
use notebook_drawing::NotesShift;
use notebook_model::Selection;
use notebook_toolbar::{BarToPlace, SpellingBar, SpellingBarKey};

use super::{SpellingMenuStage, selection_of};
use crate::shell::NotebookShell;
use crate::shell::toolbar::toolbar_width;

impl NotebookShell {
    fn open_spelling_bar(&mut self) -> Option<&mut SpellingBar> {
        match &mut self.spelling.menu.as_mut()?.stage {
            SpellingMenuStage::Open { bar, .. } => Some(bar),
            _ => None,
        }
    }

    /// Whether the spelling bar is open, so that a hardware keyboard's keys go to it and not to the text.
    #[must_use]
    pub fn spelling_bar_is_open(&self) -> bool {
        (self.spelling.menu.as_ref())
            .is_some_and(|menu| matches!(menu.stage, SpellingMenuStage::Open { .. }))
    }

    /// `event` with the primary button in place of any other of a mouse's that goes down while the spelling bar is
    /// open, over it or beside it, and in place of the same button as it is let go. One that goes down while the mouse
    /// holds another button's press stays itself.
    pub fn with_primary_button_while_spelling_bar_is_open(
        &mut self,
        event: HostEvent,
    ) -> HostEvent {
        let is_open = self.spelling_bar_is_open();
        self.spelling
            .held_mouse_buttons
            .with_primary_button(event, is_open)
    }

    pub(in crate::shell) fn offer_key_to_spelling_bar(&mut self, key: &KeyEvent) -> EventOutcome {
        let taken = self
            .open_spelling_bar()
            .map_or(SpellingBarKey::NotTaken, |bar| bar.take_key(key));
        match taken {
            SpellingBarKey::NotTaken => return EventOutcome::Ignored,
            SpellingBarKey::Taken => self.requests.push(HostRequest::Frame),
            SpellingBarKey::Chose(choice) => self.choose_in_spelling_menu(choice),
        }
        EventOutcome::Handled
    }

    /// The bar a finger's tap opened on a misspelled word, if one is open and has a place beside the word.
    #[must_use]
    pub fn placed_spelling_bar(&self) -> Option<&SpellingBar> {
        match &self.spelling.menu.as_ref()?.stage {
            SpellingMenuStage::Open { bar, .. } => bar.is_placed().then_some(&**bar),
            _ => None,
        }
    }

    pub(in crate::shell) fn place_spelling_bar_for_frame(
        &mut self,
        state: &HostState,
        shift: NotesShift,
    ) {
        let Some(mut menu) = self.spelling.menu.take() else {
            return;
        };
        let word = selection_of(menu.pressed.block, &menu.block_text, &menu.pressed.word);
        if let SpellingMenuStage::Open { bar, .. } = &mut menu.stage {
            bar.set_theme(Theme::for_host(state));
            bar.arrange_within(toolbar_width(state));
            bar.place_by(|placement, size| {
                let selection = Selection::of_text(word?);
                self.place_bar_beside(state, shift, &BarToPlace { selection, size }, placement)
            });
        }
        self.spelling.menu = Some(menu);
        if self.spelling_bar_is_open() && self.placed_spelling_bar().is_none() {
            self.forget_spelling_menu();
        }
    }
}
