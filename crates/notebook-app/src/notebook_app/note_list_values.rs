use std::rc::Rc;

use drawing::Colour;
use notebook_notes_sidebar::{NoteListLook, NoteRow, NotesSidebarMenuOpener};
use reactive_values::{Derived, Reactive, Readable, derived};

use super::SharedShell;
use crate::shell::{NoteListLookSources, NotebookShell};

const NOTE_LIST_LOOK: &str = "note list look";
const NOTE_ROWS: &str = "note rows";

#[derive(Clone, Copy, Debug)]
pub(super) struct NoteListValues {
    pub(super) look: Derived<NoteListLook>,
    pub(super) rows: Derived<Vec<NoteRow>>,
    look_sources: Reactive<NoteListLookSources>,
}

impl NoteListValues {
    pub(super) fn of(shared: &SharedShell, search_text: Reactive<String>) -> Self {
        let revisions = shared.borrow_mut().keep_note_list_revisions();
        let look_sources = Reactive::new(
            "note list look sources",
            shared.borrow().note_list_look_sources(),
        );
        let rows_shell = Rc::clone(shared);
        let rows = derived(NOTE_ROWS, move || {
            revisions.rows.with(|_| ());
            rows_shell.borrow().note_rows()
        });
        let look_shell = Rc::clone(shared);
        let look = derived(NOTE_LIST_LOOK, move || {
            revisions.look.with(|_| ());
            search_text.with(|_| ());
            look_sources.with(|sources| look_shell.borrow().note_list_look(sources))
        });
        Self {
            look,
            rows,
            look_sources,
        }
    }

    pub(super) fn stamp(self, shell: &NotebookShell) {
        self.look_sources.set(shell.note_list_look_sources());
    }

    pub(super) fn paper(self) -> Derived<Option<Colour>> {
        let sources = self.look_sources;
        derived("notes sidebar paper", move || {
            sources.with(|sources| sources.paper)
        })
    }

    pub(super) fn notes_sidebar_menu_opener(self) -> Derived<Option<NotesSidebarMenuOpener>> {
        let sources = self.look_sources;
        derived("notes sidebar menu opener", move || {
            sources.with(|sources| sources.notes_sidebar_menu.as_ref().map(|menu| menu.opener))
        })
    }

    pub(super) fn runs_of(self, name: &str) -> Option<u64> {
        [
            (NOTE_LIST_LOOK, self.look.runs()),
            (NOTE_ROWS, self.rows.runs()),
        ]
        .into_iter()
        .find_map(|(derived_name, runs)| (derived_name == name).then_some(runs))
    }
}
