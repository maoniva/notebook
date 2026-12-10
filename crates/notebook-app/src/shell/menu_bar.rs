use host_contract::{
    EventOutcome, HostEvent, HostEventKind, HostRequest, MenuBarItem, MenuBarMenu,
};
use notebook_editor::{NamedAction, Sidebar, action_named};

use super::NotebookShell;

const MAKE_MENU_BAR: &str = "make_menu_bar";

impl NotebookShell {
    pub(super) fn ask_for_menu_bar(&mut self) {
        if self.host_state.is_none() {
            return;
        }
        let hides = self.sidebars_the_menu_bar_hides();
        if self.sidebars.menu_bar_hides != Some(hides) {
            self.sidebars.menu_bar_hides = Some(hides);
            let menus = part_timing::time_part(MAKE_MENU_BAR, || menu_bar_menus(hides));
            self.requests.push(HostRequest::SetMenuBar(menus));
        }
    }

    pub(super) fn take_menu_bar_choice(&mut self, event: &HostEvent) -> Option<EventOutcome> {
        chosen_menu_bar_action(&event.kind).map(|action| self.run_action(action, event.time))
    }

    const fn sidebars_the_menu_bar_hides(&self) -> SidebarsTheMenuBarHides {
        let open = self.model.open_sidebars();
        let chrome = self.model.chrome();
        SidebarsTheMenuBarHides {
            notes: open.notes && chrome.shows_in_full(Sidebar::Notes),
            info: open.info && chrome.shows_in_full(Sidebar::Info),
        }
    }
}

/// Which sidebars the menu bar's items hide, being shown in full, rather than show: all that the menu bar changes by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SidebarsTheMenuBarHides {
    notes: bool,
    info: bool,
}

fn menu_bar_menus(hides: SidebarsTheMenuBarHides) -> Vec<MenuBarMenu> {
    let hide_or_show = |hides: bool, what: &str| {
        let verb = if hides { "Hide" } else { "Show" };
        format!("{verb} {what}")
    };
    vec![
        MenuBarMenu {
            title: "File".to_owned(),
            items: vec![item("New Note".to_owned(), 'n', NamedAction::NewNote)],
        },
        MenuBarMenu {
            title: "View".to_owned(),
            items: vec![
                item(
                    hide_or_show(hides.notes, "Notes List"),
                    '1',
                    NamedAction::ToggleSidebar(Sidebar::Notes),
                ),
                item(
                    hide_or_show(hides.info, "Note Info"),
                    '2',
                    NamedAction::ToggleSidebar(Sidebar::Info),
                ),
            ],
        },
    ]
}

/// The action of the menu bar's item that `event` chose, when it chose one the app knows.
pub fn chosen_menu_bar_action(event: &HostEventKind) -> Option<NamedAction> {
    let HostEventKind::MenuBarItemChosen { action } = event else {
        return None;
    };
    action_named(action).map(|row| row.action)
}

fn item(label: String, key: char, action: NamedAction) -> MenuBarItem {
    let name = notebook_editor::ACTIONS
        .iter()
        .find(|row| row.action == action)
        .map_or("", |row| row.name);
    MenuBarItem {
        label,
        key: Some(key),
        action: name.to_owned(),
    }
}
