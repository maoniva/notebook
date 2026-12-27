use notebook_model::NotebookId;

use super::applying::Applying;
use super::{
    InterfaceModel, LoadedNotebook, OpenSidebars, ReadFirst, SelectionShowing, SidebarArrangement,
    ToolbarShowing,
};

impl InterfaceModel {
    /// The same model with `notebook` as the current notebook, as the read at launch found it.
    #[must_use]
    pub const fn with_current_notebook(mut self, notebook: NotebookId) -> Self {
        self.current_notebook = Some(notebook);
        self
    }

    /// Which notebook the notebook view and the note list show, once the read at launch has named it.
    #[must_use]
    pub const fn current_notebook(&self) -> Option<NotebookId> {
        self.current_notebook
    }

    /// Whether the notebook view has the keyboard's focus, beside whether the window has it. While it does not, the
    /// notebook view draws no caret.
    #[must_use]
    pub const fn notebook_view_focused(&self) -> bool {
        self.notebook_view_focused
    }

    pub(super) const fn focus_notebook_view(&mut self, focused: bool) -> bool {
        let changed = self.notebook_view_focused != focused;
        self.notebook_view_focused = focused;
        changed
    }

    pub(super) fn switch_notebook(
        &mut self,
        notebook: NotebookId,
        applying: &Applying<'_, impl LoadedNotebook>,
    ) -> Result<bool, ReadFirst> {
        if self.current_notebook == Some(notebook) {
            return Ok(false);
        }
        applying.read(ReadFirst::Notebook(notebook))?;
        self.current_notebook = Some(notebook);
        self.note_list_shows = super::NoteListShows::Notes;
        self.selection = None;
        self.selection_showing = SelectionShowing::Drawn;
        self.typing_format = None;
        self.composition = None;
        self.dragged_list_item = None;
        self.platform_selection_drag = None;
        self.toolbar = ToolbarShowing::Hidden;
        if self.sidebar_arrangement == SidebarArrangement::Strip && !self.open_sidebars.info {
            self.open_sidebars = OpenSidebars {
                notes: true,
                info: false,
            };
        }
        Ok(true)
    }
}
