use notebook_editor::NoteListShows;
use notebook_notes_sidebar::{
    NotebookSwitcher, NotesSidebarLook, NotesSidebarMenuOpener, SwitcherLook,
};
use reactive_values::{Derived, Reactive, Readable, derived};

use super::SharedShell;
use super::host_values::HostValues;
use super::note_list_values::NoteListValues;
use super::strip_values::StripValues;
use crate::interface_values::InterfaceValues;
use crate::shell::NotebookShell;

#[derive(Clone, Copy, Debug)]
pub(super) struct NotesSidebarValues {
    pub(super) look: Derived<NotesSidebarLook>,
    pub(super) notebook_switcher: Derived<SwitcherLook>,
    opacity: Reactive<u8>,
}

impl NotesSidebarValues {
    pub(super) fn of(
        shared: &SharedShell,
        interface: &InterfaceValues,
        note_list: NoteListValues,
        host: HostValues,
        strip: StripValues,
    ) -> Self {
        let placed = shared.borrow_mut().keep_placed_notes_sidebar();
        let opacity = Reactive::new(
            "notes sidebar opacity",
            shared.borrow().notes_sidebar_opacity(),
        );
        let note_list_shows = interface.note_list_shows;
        let notes_sidebar_menu = note_list.notes_sidebar_menu;
        let menu_opener = derived("notes sidebar menu opener", move || {
            notes_sidebar_menu.with(|menu| menu.as_ref().map(|menu| menu.opener))
        });
        let look = derived("notes sidebar look", move || {
            let note_list_filter_menu_open =
                menu_opener.get() == Some(NotesSidebarMenuOpener::NoteListFilter);
            placed.header.with(|header| {
                header
                    .as_ref()
                    .map_or(NotesSidebarLook::HIDDEN, |header| NotesSidebarLook {
                        strip_paper: strip.paper.get(),
                        shows_recently_deleted: note_list_shows.get()
                            == NoteListShows::RecentlyDeleted,
                        ..header.look(
                            opacity.get(),
                            placed.search_field.get(),
                            note_list_filter_menu_open,
                        )
                    })
            })
        });
        let notebook_switcher = derived("notebook switcher look", move || {
            let menu_open = menu_opener.get() == Some(NotesSidebarMenuOpener::NotebookSwitcher);
            let paper = host
                .paper
                .get()
                .unwrap_or(notebook_drawing::Theme::LIGHT.paper);
            placed.notebook_switcher.with(|switcher| {
                switcher.as_ref().map_or_else(
                    || NotebookSwitcher::new(interface_kit::Theme::LIGHT).look(paper, false),
                    |switcher| switcher.look(paper, menu_open),
                )
            })
        });
        Self {
            look,
            notebook_switcher,
            opacity,
        }
    }

    pub(super) fn stamp(self, shell: &NotebookShell) {
        self.opacity.set(shell.notes_sidebar_opacity());
    }
}
