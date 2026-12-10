use notebook_notes_sidebar::{
    NotebookSwitcher, NotesSidebarLook, NotesSidebarMenuOpener, StripBacking, SwitcherLook,
};
use reactive_values::{Derived, Reactive, Readable, derived};

use super::SharedShell;
use super::note_list_values::NoteListValues;
use crate::shell::NotebookShell;

const NOTES_SIDEBAR_LOOK: &str = "notes sidebar look";
const NOTEBOOK_SWITCHER_LOOK: &str = "notebook switcher look";

#[derive(Clone, Copy, Debug)]
pub(super) struct NotesSidebarValues {
    pub(super) look: Derived<NotesSidebarLook>,
    pub(super) notebook_switcher: Derived<SwitcherLook>,
    opacity: Reactive<u8>,
    strip_backing: Reactive<Option<StripBacking>>,
}

impl NotesSidebarValues {
    pub(super) fn of(shared: &SharedShell, note_list: NoteListValues) -> Self {
        let placed = shared.borrow_mut().keep_placed_notes_sidebar();
        let opacity = Reactive::new(
            "notes sidebar opacity",
            shared.borrow().notes_sidebar_opacity(),
        );
        let strip_backing = Reactive::new("strip backing", shared.borrow().strip_backing());
        let sources = note_list.look_sources;
        let menu_opener = derived("notes sidebar menu opener", move || {
            sources.with(|sources| sources.notes_sidebar_menu.as_ref().map(|menu| menu.opener))
        });
        let paper = derived("notes sidebar paper", move || {
            sources.with(|sources| sources.paper)
        });
        let look = derived(NOTES_SIDEBAR_LOOK, move || {
            let note_order_menu_open = menu_opener.get() == Some(NotesSidebarMenuOpener::NoteOrder);
            placed.header.with(|header| {
                header
                    .as_ref()
                    .map_or(NotesSidebarLook::HIDDEN, |header| NotesSidebarLook {
                        strip_backing: strip_backing.get(),
                        ..header.look(
                            opacity.get(),
                            placed.search_field.get(),
                            note_order_menu_open,
                        )
                    })
            })
        });
        let notebook_switcher = derived(NOTEBOOK_SWITCHER_LOOK, move || {
            let menu_open = menu_opener.get() == Some(NotesSidebarMenuOpener::NotebookSwitcher);
            let paper = paper.get().unwrap_or(notebook_drawing::Theme::LIGHT.paper);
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
            strip_backing,
        }
    }

    pub(super) fn stamp(self, shell: &NotebookShell) {
        self.opacity.set(shell.notes_sidebar_opacity());
        self.strip_backing.set(shell.strip_backing());
    }

    pub(super) fn runs_of(self, name: &str) -> Option<u64> {
        match name {
            NOTES_SIDEBAR_LOOK => Some(self.look.runs()),
            NOTEBOOK_SWITCHER_LOOK => Some(self.notebook_switcher.runs()),
            _ => None,
        }
    }
}
