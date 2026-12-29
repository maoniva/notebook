use geometry::{Point, Rect};
use host_contract::{
    EventOutcome, HostRequest, HostTime, Menus, PointerButton, RequestId, ServiceRequest,
    ServiceResult,
};
use interface_kit::{ControlId, MenuContent, MenuFrom, MenuItem, MenuOpenedBy, MenuShown};
use notebook_editor::{Action, NamedAction, PasteStyle, RightClicked, ToolbarShowing};

use super::NotebookShell;
use super::clipboard::formats_that_allow_paste;
use super::spelling_menu::{PressedWord, SpellingMenuItem};

const CONTEXT_MENU: ControlId = ControlId::new("context menu", 0);

/// An item of the context menu, which a right-click in the notebook view opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContextMenuItem {
    /// A choice for the misspelled word under the pointer.
    Spelling(SpellingMenuItem),
    /// Shows what the platform knows of the selected text.
    LookUp,
    /// What the menu bar's Edit menu holds under the same words.
    Edit(NamedAction),
}

#[derive(Clone, Debug)]
pub(super) struct SpellingChoices {
    pub(super) word: String,
    pub(super) word_rect: Rect,
    pub(super) items: Vec<MenuItem<SpellingMenuItem>>,
}

#[derive(Clone, Debug)]
pub(super) struct ContextMenu {
    right_clicked_at: Point,
    toolbar_comes_back: bool,
    clipboard: ClipboardChecked,
    shown: Option<MenuShown<ContextMenuItem>>,
}

#[derive(Clone, Copy, Debug)]
enum ClipboardChecked {
    Awaited(RequestId),
    CanBePasted(bool),
}

impl NotebookShell {
    pub(super) fn open_context_menu_on_right_click(
        &mut self,
        point: Point,
        time: HostTime,
    ) -> EventOutcome {
        let misspelled = self.underlined_word_at(point);
        self.end_composition_for_own_change();
        let toolbar_showed = self.model.toolbar() == ToolbarShowing::Shown;
        let selection = self.selection();
        let mut selecting = std::mem::take(&mut self.pointer_selecting);
        let right_clicked = self
            .placing_caret()
            .and_then(|placing| selecting.press_secondary(point, selection, &placing));
        self.pointer_selecting = selecting;
        let Some(right_clicked) = right_clicked else {
            return EventOutcome::Ignored;
        };
        let keeps_selection = right_clicked == RightClicked::OnSelection;
        self.select_for_context_menu(right_clicked, misspelled, time);
        self.focus_the_notebook_view_by_pointer();
        if !keeps_selection {
            self.hold_toolbar_back_over_selection();
        }
        self.context_menu = Some(ContextMenu {
            right_clicked_at: point,
            toolbar_comes_back: toolbar_showed && keeps_selection,
            clipboard: self.check_clipboard_for_context_menu(),
            shown: None,
        });
        self.open_context_menu_once_answered();
        EventOutcome::Handled
    }

    fn select_for_context_menu(
        &mut self,
        right_clicked: RightClicked,
        misspelled: Option<PressedWord>,
        time: HostTime,
    ) {
        match right_clicked {
            RightClicked::OnSelection => {
                self.apply_action(Action::HideToolbar, time);
                if let Some(word) = misspelled.filter(|word| self.is_selected(word)) {
                    self.ask_for_spellings_of(word);
                }
            }
            RightClicked::Elsewhere(selection) => {
                if !misspelled.is_some_and(|word| self.select_misspelled_word(word, time)) {
                    let press = Action::Press {
                        selection,
                        button: PointerButton::Secondary,
                    };
                    self.apply_action(press, time);
                }
            }
        }
    }

    fn check_clipboard_for_context_menu(&mut self) -> ClipboardChecked {
        if !self.selection_has_a_place_to_paste() {
            return ClipboardChecked::CanBePasted(false);
        }
        ClipboardChecked::Awaited(self.ask_for_service(ServiceRequest::CheckClipboard {
            formats: formats_that_allow_paste(PasteStyle::Copied),
        }))
    }

    pub(super) fn take_clipboard_check_for_context_menu(
        &mut self,
        id: RequestId,
        result: &ServiceResult,
    ) -> bool {
        let awaiting = self.context_menu.as_mut().filter(
            |menu| matches!(menu.clipboard, ClipboardChecked::Awaited(asked) if asked == id),
        );
        let Some(menu) = awaiting else {
            return false;
        };
        menu.clipboard =
            ClipboardChecked::CanBePasted(*result == ServiceResult::ClipboardChecked(true));
        self.open_context_menu_once_answered();
        true
    }

    pub(super) fn open_context_menu_once_answered(&mut self) {
        let Some(menu) = self
            .context_menu
            .as_ref()
            .filter(|menu| menu.shown.is_none())
        else {
            return;
        };
        let ClipboardChecked::CanBePasted(can_be_pasted) = menu.clipboard else {
            return;
        };
        let right_clicked_at = menu.right_clicked_at;
        if self.awaits_suggested_spellings() {
            return;
        }
        let spelling = if self.spelling.menu.is_some() {
            let Some(choices) = self.take_spelling_choices_into_context_menu() else {
                self.forget_menus_over_text();
                return;
            };
            Some(choices)
        } else {
            None
        };
        let shown = MenuShown {
            from: self.context_menu_opens_from(right_clicked_at, spelling.as_ref()),
            content: self.context_menu_content(spelling, can_be_pasted),
            opened_by: MenuOpenedBy::Release,
        };
        if let Some(menu) = self.context_menu.as_mut() {
            menu.shown = Some(shown);
            self.requests.push(HostRequest::Frame);
        }
    }

    fn context_menu_opens_from(
        &self,
        right_clicked_at: Point,
        spelling: Option<&SpellingChoices>,
    ) -> MenuFrom {
        let platform_shows_menus =
            self.host_state_is(|host| host.abilities.menus == Menus::Platform);
        spelling
            .filter(|_| !platform_shows_menus)
            .map_or(MenuFrom::PointOverText(right_clicked_at), |choices| {
                MenuFrom::Text(choices.word_rect)
            })
    }

    fn context_menu_content(
        &self,
        spelling: Option<SpellingChoices>,
        can_be_pasted: bool,
    ) -> MenuContent<ContextMenuItem> {
        let (label, mut items) = spelling.map_or_else(
            || ("Edit".to_owned(), Vec::new()),
            |choices| {
                let mut items: Vec<_> = choices
                    .items
                    .into_iter()
                    .map(|item| item.with_key(ContextMenuItem::Spelling))
                    .collect();
                items.push(MenuItem::Section);
                (choices.word, items)
            },
        );
        if let Some(label) = self.look_up_label() {
            items.push(MenuItem::item(ContextMenuItem::LookUp, &label));
            items.push(MenuItem::Section);
        }
        let edit_items = self.clipboard_items_over_selection(can_be_pasted);
        items.extend(edit_items.map(|(label, action, enabled)| {
            MenuItem::item(ContextMenuItem::Edit(action), label).enabled(enabled)
        }));
        MenuContent {
            id: CONTEXT_MENU,
            label,
            items,
        }
    }

    /// The context menu, if it is open.
    #[must_use]
    pub fn opened_context_menu(&self) -> Option<&MenuShown<ContextMenuItem>> {
        self.context_menu.as_ref()?.shown.as_ref()
    }

    /// Carries out the item chosen in the context menu, which closes it.
    pub fn choose_in_context_menu(&mut self, item: ContextMenuItem) {
        let Some(ContextMenu {
            right_clicked_at, ..
        }) = self.context_menu.take()
        else {
            return;
        };
        self.requests.push(HostRequest::Frame);
        match item {
            ContextMenuItem::Spelling(item) => self.choose_in_spelling_menu(item),
            ContextMenuItem::LookUp => {
                self.forget_spelling_menu();
                self.look_up_selection(right_clicked_at);
            }
            ContextMenuItem::Edit(action) => {
                self.forget_spelling_menu();
                self.run_action_named_by_input(action, self.last_event_time);
            }
        }
    }

    /// Closes the context menu with nothing chosen. A toolbar that showed over the selection the person had made comes
    /// back.
    pub fn close_context_menu(&mut self) {
        let comes_back = self
            .context_menu
            .as_ref()
            .is_some_and(|menu| menu.toolbar_comes_back);
        self.forget_menus_over_text();
        if comes_back {
            self.apply_action(Action::ShowToolbar, self.last_event_time);
        }
    }

    pub(super) fn drop_context_menu_awaited(&mut self) {
        self.context_menu.take_if(|menu| menu.shown.is_none());
    }

    pub(super) fn forget_menus_over_text(&mut self) {
        if let Some(menu) = self.context_menu.take()
            && menu.shown.is_some()
        {
            self.requests.push(HostRequest::Frame);
        }
        self.forget_spelling_menu();
    }

    pub(super) const fn a_menu_over_text_holds_toolbar_back(&self) -> bool {
        self.context_menu.is_some() || self.spelling.menu.is_some()
    }
}
