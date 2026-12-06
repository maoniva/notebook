use host_contract::{EventOutcome, HostEventKind, HostRequest, HostTime, MenuBarItem, MenuBarMenu};
use notebook_editor::{NamedAction, Sidebar, action_named};

use super::NotebookShell;

impl NotebookShell {
    pub(super) fn ask_for_menu_bar(&mut self) {
        if self.host_state.is_none() {
            return;
        }
        let menus = self.menu_bar_menus();
        if self.sidebars.menu_bar_asked.as_ref() != Some(&menus) {
            self.sidebars.menu_bar_asked = Some(menus.clone());
            self.requests.push(HostRequest::SetMenuBar(menus));
        }
    }

    pub(super) fn take_menu_bar_choice(
        &mut self,
        event: &HostEventKind,
        time: HostTime,
    ) -> EventOutcome {
        let HostEventKind::MenuBarItemChosen { action } = event else {
            return EventOutcome::Ignored;
        };
        action_named(action).map_or(EventOutcome::Ignored, |row| {
            self.run_action(row.action, time)
        })
    }

    fn menu_bar_menus(&self) -> Vec<MenuBarMenu> {
        let open = self.model.open_sidebars();
        let chrome = self.model.chrome();
        let shown_or_hidden = |open: bool, sidebar: Sidebar, what: &str| {
            let verb = if open && chrome.shows_in_full(sidebar) {
                "Hide"
            } else {
                "Show"
            };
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
                        shown_or_hidden(open.notes, Sidebar::Notes, "Notes List"),
                        '1',
                        NamedAction::ToggleSidebar(Sidebar::Notes),
                    ),
                    item(
                        shown_or_hidden(open.info, Sidebar::Info, "Note Info"),
                        '2',
                        NamedAction::ToggleSidebar(Sidebar::Info),
                    ),
                ],
            },
        ]
    }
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
