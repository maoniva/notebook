use host_contract::{
    EventOutcome, HostEvent, HostEventKind, HostRequest, InputSelection, MenuBar, MenuBarEntry,
    MenuBarItem, MenuBarItemEnabled, MenuBarKey, MenuBarMenu, ModifierKey, TextInputDocument,
};
use notebook_editor::{ACTIONS, ActionRow, ChordKey, NamedAction, PasteStyle, Sidebar};
use notebook_settings::SpellingInEffect;

use super::NotebookShell;
use super::clipboard::formats_that_allow_paste;

const CLIPBOARD_ITEMS: [(&str, NamedAction); 5] = [
    ("Cut", NamedAction::Cut),
    ("Copy", NamedAction::Copy),
    ("Copy as Markdown", NamedAction::CopyAsMarkdown),
    ("Paste", NamedAction::Paste),
    ("Paste and Match Style", NamedAction::PasteAndMatchStyle),
];

const MAKE_MENU_BAR: &str = "make_menu_bar";

/// What the menu bar was last made from, and the selection of the text field that has the focus now, if one does.
#[derive(Debug, Default)]
pub struct ShownMenuBar {
    made_from: Option<WhatTheMenuBarShows>,
    field_selection: Option<InputSelection>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct WhatTheMenuBarShows {
    hides: SidebarsTheMenuBarHides,
    menu_bar_edit_menu_acts_on: MenuBarEditMenuActsOn,
    spelling: Option<SpellingInEffect>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct SidebarsTheMenuBarHides {
    notes: bool,
    info: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MenuBarEditMenuActsOn {
    NotebookView {
        has_caret_or_selection: bool,
        has_characters_selected: bool,
        has_something_to_copy: bool,
        has_a_place_to_paste: bool,
        steps: StepsTheMenuBarOffers,
    },
    TextField {
        has_characters_selected: bool,
        in_dialog_or_pane: bool,
    },
    DialogOrPaneWithNoFieldFocused,
    AnotherControlFocused(StepsTheMenuBarOffers),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct StepsTheMenuBarOffers {
    to_undo: bool,
    to_redo: bool,
}

impl StepsTheMenuBarOffers {
    const fn enabled(self, action: NamedAction) -> Option<MenuBarItemEnabled> {
        match action {
            NamedAction::Undo => Some(always_if(self.to_undo)),
            NamedAction::Redo => Some(always_if(self.to_redo)),
            _ => None,
        }
    }
}

impl NotebookShell {
    /// Takes in what `focused_field_selection` gives, the selection of the text field that has the keyboard's focus, or
    /// `None` while none has, for the menu bar asked of the host next. It is not asked while the notebook view has the
    /// focus and no dialog shows, since finding the field walks the views and this runs after every event.
    pub fn follow_text_field_for_menu_bar(
        &mut self,
        focused_field_selection: impl FnOnce() -> Option<InputSelection>,
    ) {
        self.menu_bar.field_selection =
            if self.model.notebook_view_focused() && !self.dialog_or_settings_pane_shows() {
                None
            } else {
                focused_field_selection()
            };
    }

    pub(super) fn ask_for_menu_bar(&mut self) {
        if self.host_state.is_none() {
            return;
        }
        let shows = WhatTheMenuBarShows {
            hides: self.sidebars_the_menu_bar_hides(),
            menu_bar_edit_menu_acts_on: self.menu_bar_edit_menu_acts_on(),
            spelling: self
                .settings
                .spelling_in_effect()
                .filter(|_| self.checker_finds_and_replaces()),
        };
        if self.menu_bar.made_from != Some(shows) {
            self.menu_bar.made_from = Some(shows);
            let menu_bar = part_timing::time_part(MAKE_MENU_BAR, || menu_bar(shows));
            self.requests.push(HostRequest::SetMenuBar(menu_bar));
        }
    }

    pub(super) fn take_menu_bar_choice(&mut self, event: &HostEvent) -> Option<EventOutcome> {
        chosen_menu_bar_action(&event.kind).map(|action| {
            if self.key_names_action_here(action) {
                self.run_action_named_by_input(action, event.time)
            } else {
                EventOutcome::Ignored
            }
        })
    }

    /// The key to take in place of `event`, when it chose an item of the menu bar's Edit menu outside its Spelling
    /// submenu while a dialog is open or, as `field_has_focus` says when asked, a text field has the keyboard's focus,
    /// so that the item does there what its key does.
    #[must_use]
    pub fn key_in_place_of_menu_bar_choice(
        &self,
        event: &HostEvent,
        field_has_focus: impl FnOnce() -> bool,
    ) -> Option<HostEvent> {
        let row = chosen_menu_bar_row(&event.kind)?;
        let dialog_or_pane_shows = self.dialog_or_settings_pane_shows();
        let acts_as_its_key = if row.action == NamedAction::StartSearch {
            dialog_or_pane_shows
        } else {
            row.action.edits_what_has_the_focus() && (dialog_or_pane_shows || field_has_focus())
        };
        if !acts_as_its_key {
            return None;
        }
        let conventions = self.host_state.as_ref()?.abilities.key_conventions;
        let chord = row.keys(conventions).first()?;
        Some(HostEvent {
            time: event.time,
            kind: HostEventKind::Key(chord.pressed()),
        })
    }

    /// Whether `event` is the key or the menu bar's item that opens and closes the settings pane, come while the pane
    /// or a dialog shows, so that a dialog may be asking.
    #[must_use]
    pub fn event_toggles_the_settings_pane_where_a_dialog_may_ask(
        &self,
        event: &HostEvent,
    ) -> bool {
        if !self.dialog_or_settings_pane_shows() {
            return false;
        }
        let action = match &event.kind {
            HostEventKind::Key(key) => self.action_of_key(key),
            kind => chosen_menu_bar_action(kind),
        };
        action == Some(NamedAction::ToggleSettingsPane)
    }

    /// The menu bar's choice to take in place of `event`, when it is a key for an action that applies over the open
    /// settings pane, which keeps every key, so that the key does there what the menu bar's item does on the Mac.
    #[must_use]
    pub fn choice_in_place_of_key_over_settings_pane(
        &self,
        event: &HostEvent,
    ) -> Option<HostEvent> {
        let HostEventKind::Key(key) = &event.kind else {
            return None;
        };
        if !self.model.settings_pane_open() {
            return None;
        }
        let action = self
            .action_of_key(key)
            .filter(|action| action.applies_over_the_settings_pane())?;
        Some(HostEvent {
            time: event.time,
            kind: HostEventKind::MenuBarItemChosen {
                action: action_row(action)?.name.to_owned(),
            },
        })
    }

    const fn sidebars_the_menu_bar_hides(&self) -> SidebarsTheMenuBarHides {
        let open = self.model.open_sidebars();
        let chrome = self.model.chrome();
        SidebarsTheMenuBarHides {
            notes: open.notes && chrome.shows_in_full(Sidebar::Notes),
            info: open.info && chrome.shows_in_full(Sidebar::Info),
        }
    }

    fn menu_bar_edit_menu_acts_on(&self) -> MenuBarEditMenuActsOn {
        let in_dialog_or_pane = self.dialog_or_settings_pane_shows();
        if let Some(selection) = self.menu_bar.field_selection {
            return MenuBarEditMenuActsOn::TextField {
                has_characters_selected: selection.anchor != selection.head,
                in_dialog_or_pane,
            };
        }
        if in_dialog_or_pane {
            return MenuBarEditMenuActsOn::DialogOrPaneWithNoFieldFocused;
        }
        if self.model.notebook_view_focused() {
            self.edit_menu_acts_on_notebook_view()
        } else {
            MenuBarEditMenuActsOn::AnotherControlFocused(self.steps_the_menu_bar_offers())
        }
    }

    fn steps_the_menu_bar_offers(&self) -> StepsTheMenuBarOffers {
        StepsTheMenuBarOffers {
            to_undo: TextInputDocument::has_step_to_undo(self),
            to_redo: TextInputDocument::has_step_to_redo(self),
        }
    }

    fn edit_menu_acts_on_notebook_view(&self) -> MenuBarEditMenuActsOn {
        let selection = self.selection();
        MenuBarEditMenuActsOn::NotebookView {
            has_caret_or_selection: selection.is_some(),
            has_characters_selected: self.selection_holds_characters(),
            has_something_to_copy: selection.is_some_and(|selection| !selection.is_caret()),
            has_a_place_to_paste: self.selection_has_a_place_to_paste(),
            steps: self.steps_the_menu_bar_offers(),
        }
    }

    pub(super) fn selection_has_a_place_to_paste(&self) -> bool {
        self.selection()
            .is_some_and(|selection| !selection.holds_a_note_date_alone())
    }

    pub(super) fn clipboard_items_over_selection(
        &self,
        clipboard_can_be_pasted: bool,
    ) -> [(&'static str, NamedAction, bool); 5] {
        let acts_on = self.edit_menu_acts_on_notebook_view();
        CLIPBOARD_ITEMS.map(|(label, action)| {
            let enabled = match acts_on.enabled(action) {
                MenuBarItemEnabled::Always => true,
                MenuBarItemEnabled::Never => false,
                MenuBarItemEnabled::WhileClipboardHolds(_) => clipboard_can_be_pasted,
            };
            (label, action, enabled)
        })
    }
}

fn menu_bar(shows: WhatTheMenuBarShows) -> MenuBar {
    MenuBar {
        application_menu: vec![menu_bar_item(
            "Appearance…",
            NamedAction::ToggleSettingsPane,
            MenuBarItemEnabled::Always,
        )],
        menus: menu_bar_menus(shows),
    }
}

fn menu_bar_menus(shows: WhatTheMenuBarShows) -> Vec<MenuBarMenu> {
    let hide_or_show = |hides: bool, what: &str| {
        let verb = if hides { "Hide" } else { "Show" };
        format!("{verb} {what}")
    };
    let always = |label: &str, action| item(label, action, MenuBarItemEnabled::Always);
    vec![
        MenuBarMenu {
            title: "File".to_owned(),
            entries: vec![always("New Note", NamedAction::NewNote)],
        },
        menu_bar_edit_menu(shows),
        MenuBarMenu {
            title: "View".to_owned(),
            entries: vec![
                always(
                    &hide_or_show(shows.hides.notes, "Notes List"),
                    NamedAction::ToggleSidebar(Sidebar::Notes),
                ),
                always(
                    &hide_or_show(shows.hides.info, "Note Info"),
                    NamedAction::ToggleSidebar(Sidebar::Info),
                ),
            ],
        },
    ]
}

fn menu_bar_edit_menu(shows: WhatTheMenuBarShows) -> MenuBarMenu {
    let acts_on = shows.menu_bar_edit_menu_acts_on;
    let edit = |(label, action): (&str, NamedAction)| item(label, action, acts_on.enabled(action));
    let [cut, copy, copy_as_markdown, paste, paste_and_match_style] = CLIPBOARD_ITEMS;
    let mut entries = vec![
        edit(("Undo", NamedAction::Undo)),
        edit(("Redo", NamedAction::Redo)),
        MenuBarEntry::Separator,
        edit(cut),
        edit(copy),
        edit(copy_as_markdown),
        edit(paste),
        edit(paste_and_match_style),
        edit(("Select All", NamedAction::SelectAll)),
        MenuBarEntry::Separator,
        edit(("Find", NamedAction::StartSearch)),
    ];
    entries.extend(shows.spelling.map(spelling_submenu));
    MenuBarMenu {
        title: "Edit".to_owned(),
        entries,
    }
}

fn spelling_submenu(spelling: SpellingInEffect) -> MenuBarEntry {
    let switch = |label: &str, action, checked| {
        MenuBarEntry::Item(MenuBarItem {
            checked,
            ..menu_bar_item(label, action, MenuBarItemEnabled::Always)
        })
    };
    MenuBarEntry::Submenu(MenuBarMenu {
        title: "Spelling".to_owned(),
        entries: vec![
            switch(
                "Check Spelling While Typing",
                NamedAction::ToggleCheckSpelling,
                spelling.check_spelling,
            ),
            switch(
                "Correct Spelling Automatically",
                NamedAction::ToggleCorrectSpelling,
                spelling.correct_spelling,
            ),
        ],
    })
}

impl MenuBarEditMenuActsOn {
    fn enabled(self, action: NamedAction) -> MenuBarItemEnabled {
        match self {
            Self::NotebookView {
                has_caret_or_selection,
                has_characters_selected,
                has_something_to_copy,
                has_a_place_to_paste,
                steps,
            } => match action {
                NamedAction::Cut => always_if(has_characters_selected),
                NamedAction::Copy | NamedAction::CopyAsMarkdown => always_if(has_something_to_copy),
                NamedAction::Paste if has_a_place_to_paste => {
                    MenuBarItemEnabled::WhileClipboardHolds(formats_that_allow_paste(
                        PasteStyle::Copied,
                    ))
                }
                NamedAction::PasteAndMatchStyle if has_a_place_to_paste => {
                    MenuBarItemEnabled::WhileClipboardHolds(formats_that_allow_paste(
                        PasteStyle::AtTheCaret,
                    ))
                }
                NamedAction::StartSearch => MenuBarItemEnabled::Always,
                NamedAction::SelectAll => always_if(has_caret_or_selection),
                _ => steps.enabled(action).unwrap_or(MenuBarItemEnabled::Never),
            },
            Self::TextField {
                has_characters_selected,
                in_dialog_or_pane,
            } => match action {
                NamedAction::Cut | NamedAction::Copy => always_if(has_characters_selected),
                NamedAction::Paste => MenuBarItemEnabled::WhileClipboardHolds(
                    formats_that_allow_paste(PasteStyle::AtTheCaret),
                ),
                NamedAction::SelectAll => MenuBarItemEnabled::Always,
                NamedAction::StartSearch => always_if(!in_dialog_or_pane),
                _ => MenuBarItemEnabled::Never,
            },
            Self::DialogOrPaneWithNoFieldFocused => MenuBarItemEnabled::Never,
            Self::AnotherControlFocused(steps) => steps
                .enabled(action)
                .unwrap_or_else(|| always_if(action.applies_while_another_control_has_the_focus())),
        }
    }
}

const fn always_if(can_act: bool) -> MenuBarItemEnabled {
    if can_act {
        MenuBarItemEnabled::Always
    } else {
        MenuBarItemEnabled::Never
    }
}

/// The action of the menu bar's item that `event` chose, when it chose one the app knows.
pub fn chosen_menu_bar_action(event: &HostEventKind) -> Option<NamedAction> {
    chosen_menu_bar_row(event).map(|row| row.action)
}

fn chosen_menu_bar_row(event: &HostEventKind) -> Option<&'static ActionRow> {
    let HostEventKind::MenuBarItemChosen { action } = event else {
        return None;
    };
    notebook_editor::action_named(action)
}

fn item(label: &str, action: NamedAction, enabled: MenuBarItemEnabled) -> MenuBarEntry {
    MenuBarEntry::Item(menu_bar_item(label, action, enabled))
}

fn menu_bar_item(label: &str, action: NamedAction, enabled: MenuBarItemEnabled) -> MenuBarItem {
    let row = action_row(action);
    MenuBarItem {
        label: label.to_owned(),
        key: row.and_then(menu_bar_key),
        action: row.map_or("", |row| row.name).to_owned(),
        enabled,
        checked: false,
    }
}

fn action_row(action: NamedAction) -> Option<&'static ActionRow> {
    ACTIONS.iter().find(|row| row.action == action)
}

fn menu_bar_key(row: &ActionRow) -> Option<MenuBarKey> {
    let chord = row.command_key.first()?;
    let (ChordKey::Letter(character) | ChordKey::Digit(character)) = chord.key else {
        return None;
    };
    Some(MenuBarKey {
        character,
        shift: chord.modifiers.contains(ModifierKey::Shift),
        alt: chord.modifiers.contains(ModifierKey::Alt),
    })
}
