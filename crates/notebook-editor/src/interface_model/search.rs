use super::applying::Applying;
use super::{Ask, InterfaceModel, LoadedNotebook, SidebarArrangement};
use crate::actions::Sidebar;

impl InterfaceModel {
    /// What the note list is searched for: empty when it is not searched.
    #[must_use]
    pub fn search_text(&self) -> &str {
        &self.search_text
    }

    pub(super) fn search(&mut self, text: String) -> bool {
        let changed = self.search_text != text;
        if !text.is_empty() {
            self.note_list_shows = super::NoteListShows::Notes;
        }
        self.search_text = text;
        changed
    }

    pub(super) fn start_search(
        &mut self,
        applying: &mut Applying<'_, impl LoadedNotebook>,
    ) -> bool {
        let open = match self.sidebar_arrangement {
            SidebarArrangement::Beside => super::OpenSidebars {
                notes: true,
                ..self.open_sidebars
            },
            SidebarArrangement::Strip => super::OpenSidebars {
                notes: true,
                info: false,
            },
        };
        let _ = self.set_open_sidebars(open);
        self.chrome.keep_in_full(Sidebar::Notes);
        applying.ask(Ask::FocusSearchField);
        true
    }
}
