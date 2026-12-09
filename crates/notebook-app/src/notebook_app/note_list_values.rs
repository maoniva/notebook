use std::rc::Rc;

use drawing::Colour;
use host_contract::PointerKind;
use notebook_notes_sidebar::{
    NoteListLook, NoteRow, NoteRowMenu, NotesSidebarDialog, NotesSidebarMenu,
};
use reactive_values::{Derived, Reactive, Readable, derived};

use super::SharedShell;
use crate::shell::{NoteListLookSources, NotebookShell, StripListFades};

const NOTE_LIST_LOOK: &str = "note list look";
const NOTE_ROWS: &str = "note rows";

/// The note list's look and rows, derived values worked out from the note list only when one of its revisions or
/// another of their sources changed, and the sources the shell holds, stamped.
#[derive(Clone, Copy, Debug)]
pub(super) struct NoteListValues {
    pub(super) look: Derived<NoteListLook>,
    pub(super) rows: Derived<Vec<NoteRow>>,
    strip_fades: Reactive<Option<StripListFades>>,
    primary_pointer: Reactive<PointerKind>,
    row_menu: Reactive<Option<NoteRowMenu>>,
    menu: Reactive<Option<NotesSidebarMenu>>,
    dialog: Reactive<Option<NotesSidebarDialog>>,
}

impl NoteListValues {
    pub(super) fn of(
        shared: &SharedShell,
        paper: Reactive<Option<Colour>>,
        search_text: Reactive<String>,
    ) -> Self {
        let revisions = shared.borrow_mut().keep_note_list_revisions();
        let shell = shared.borrow();
        let strip_fades = Reactive::new("strip list fades", shell.strip_list_fades());
        let primary_pointer = Reactive::new("primary pointer", shell.primary_pointer());
        let row_menu = Reactive::new("note row menu", shell.note_row_menu());
        let menu = Reactive::new("notes sidebar menu", shell.notes_sidebar_menu());
        let dialog = Reactive::new("notes sidebar dialog", shell.notes_sidebar_dialog());
        let rows_shell = Rc::clone(shared);
        let rows = derived(NOTE_ROWS, move || {
            revisions.rows.with(|_| ());
            rows_shell.borrow().note_rows()
        });
        let look_shell = Rc::clone(shared);
        let look = derived(NOTE_LIST_LOOK, move || {
            revisions.look.with(|_| ());
            search_text.with(|_| ());
            let sources = NoteListLookSources {
                paper: paper.get(),
                primary_pointer: primary_pointer.get(),
                strip_fades: strip_fades.get(),
                row_menu: row_menu.get(),
                menu: menu.get(),
                dialog: dialog.get(),
            };
            look_shell.borrow().note_list_look(sources)
        });
        Self {
            look,
            rows,
            strip_fades,
            primary_pointer,
            row_menu,
            menu,
            dialog,
        }
    }

    pub(super) fn stamp(self, shell: &NotebookShell) {
        self.strip_fades.set(shell.strip_list_fades());
        self.primary_pointer.set(shell.primary_pointer());
        self.row_menu.set(shell.note_row_menu());
        self.menu.set(shell.notes_sidebar_menu());
        self.dialog.set(shell.notes_sidebar_dialog());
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
