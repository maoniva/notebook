use notebook_model::{NotebookId, SettingsHolder, Time, notebook_name_key};
use notebook_store::{NotebookSummary, NotebookToPut};

use crate::OpenLibrary;

impl OpenLibrary {
    /// Makes a notebook named `name` at `time`, holding no note, and lists it among [`OpenLibrary::notebooks`] by its
    /// name. It is unsaved until a save is answered; the read that opens it saves first. The name is the caller's to
    /// check: one another notebook has in any case is refused by storage, with the whole save.
    pub fn make_notebook(&mut self, id: NotebookId, name: &str, time: Time) {
        self.saving.keep_notebook_put(
            NotebookToPut {
                id,
                name: name.to_owned(),
                created: time,
            },
            time,
        );
        self.notebooks.push(NotebookSummary {
            id,
            name: name.to_owned(),
            note_count: 0,
        });
        self.list_notebooks_by_name();
    }

    /// Names the open notebook `name` from `time` on, saved a short delay after as an edit is. Does nothing while no
    /// notebook is open.
    pub fn rename_current_notebook(&mut self, name: &str, time: Time) {
        let Some(open) = self.notebook.as_mut() else {
            return;
        };
        name.clone_into(&mut open.name);
        let id = open.id;
        self.saving.keep_notebook_put(
            NotebookToPut {
                id,
                name: name.to_owned(),
                created: time,
            },
            time,
        );
        if let Some(listed) = self.notebooks.iter_mut().find(|listed| listed.id == id) {
            name.clone_into(&mut listed.name);
        }
        self.list_notebooks_by_name();
    }

    /// Removes `notebook` with every note it holds, deleted ones too, at `time`, and leaves it out of
    /// [`OpenLibrary::notebooks`]. It is unsaved until a save is answered; its caller opens another notebook, whose
    /// read saves first. A notebook's unsaved notes are saved before it is removed, in the same save. The
    /// values it held of the settings go with it.
    pub fn remove_notebook(&mut self, notebook: NotebookId, time: Time) {
        self.saving.keep_notebook_removed(notebook, time);
        self.drop_settings_of(SettingsHolder::Notebook(notebook));
        self.notebooks.retain(|listed| listed.id != notebook);
    }

    fn list_notebooks_by_name(&mut self) {
        self.notebooks.sort_by(|first, second| {
            notebook_name_key(&first.name)
                .cmp(&notebook_name_key(&second.name))
                .then_with(|| first.id.cmp(&second.id))
        });
    }
}
