use std::rc::Rc;

use notebook_notes_sidebar::{
    NoteListLook, NoteRow, NoteRowMenu, NotesSidebarDialog, NotesSidebarMenu,
};
use reactive_values::{Derived, Reactive, Readable, derived};

use super::SharedShell;
use super::host_values::HostValues;
use super::strip_values::StripValues;
use crate::shell::{NoteListLookSources, NotebookShell};

const NOTE_LIST_LOOK: &str = "note list look";
const NOTE_ROWS: &str = "note rows";

#[derive(Clone, Copy, Debug)]
pub(super) struct NoteListValues {
    pub(super) look: Derived<NoteListLook>,
    pub(super) rows: Derived<Vec<NoteRow>>,
    pub(super) notes_sidebar_menu: Reactive<Option<NotesSidebarMenu>>,
    row_menu: Reactive<Option<NoteRowMenu>>,
    notes_sidebar_dialog: Reactive<Option<NotesSidebarDialog>>,
}

impl NoteListValues {
    pub(super) fn of(
        shared: &SharedShell,
        search_text: Reactive<String>,
        host: HostValues,
        strip: StripValues,
    ) -> Self {
        let revisions = shared.borrow_mut().keep_note_list_revisions();
        let row_menu = Reactive::new(
            "note row menu",
            shared.borrow().opened_note_row_menu().cloned(),
        );
        let notes_sidebar_menu = Reactive::new(
            "notes sidebar menu",
            shared.borrow().opened_notes_sidebar_menu().cloned(),
        );
        let notes_sidebar_dialog = Reactive::new(
            "notes sidebar dialog",
            shared.borrow().opened_notes_sidebar_dialog().cloned(),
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
            look_shell.borrow().note_list_look(NoteListLookSources {
                paper: host.paper.get(),
                primary_pointer: host.primary_pointer.get(),
                strip_fades: strip.list_fades.get(),
                row_menu: row_menu.get(),
                notes_sidebar_menu: notes_sidebar_menu.get(),
                notes_sidebar_dialog: notes_sidebar_dialog.get(),
            })
        });
        Self {
            look,
            rows,
            notes_sidebar_menu,
            row_menu,
            notes_sidebar_dialog,
        }
    }

    pub(super) fn stamp(self, shell: &NotebookShell) {
        self.row_menu.set_when_changed(
            |held| held.as_ref() == shell.opened_note_row_menu(),
            || shell.opened_note_row_menu().cloned(),
        );
        self.notes_sidebar_menu.set_when_changed(
            |held| held.as_ref() == shell.opened_notes_sidebar_menu(),
            || shell.opened_notes_sidebar_menu().cloned(),
        );
        self.notes_sidebar_dialog.set_when_changed(
            |held| held.as_ref() == shell.opened_notes_sidebar_dialog(),
            || shell.opened_notes_sidebar_dialog().cloned(),
        );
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
