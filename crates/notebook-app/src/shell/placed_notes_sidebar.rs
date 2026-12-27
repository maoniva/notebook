use notebook_notes_sidebar::{NotebookSwitcher, NotesSidebarControls, NotesSidebarHeader};
use reactive_values::Reactive;

use super::NotebookShell;
use super::sidebars::ShownSidebars;

/// The values that hold the notes sidebar's header, controls and notebook switcher as they were last placed.
#[derive(Clone, Copy, Debug)]
pub struct PlacedNotesSidebar {
    /// The header, or `None` before the app starts.
    pub header: Reactive<Option<NotesSidebarHeader>>,
    /// The controls over its foot, while they are placed.
    pub controls: Reactive<Option<NotesSidebarControls>>,
    /// The notebook switcher, or `None` before the app starts.
    pub notebook_switcher: Reactive<Option<NotebookSwitcher>>,
}

impl PlacedNotesSidebar {
    fn of(sidebars: &ShownSidebars) -> Self {
        Self {
            header: Reactive::new("notes sidebar header", sidebars.notes_header.clone()),
            controls: Reactive::new("notes sidebar controls", sidebars.controls),
            notebook_switcher: Reactive::new(
                "notebook switcher",
                sidebars.notebook_switcher.clone(),
            ),
        }
    }

    fn write(self, sidebars: &ShownSidebars) {
        self.header.set_when_changed(
            |held| *held == sidebars.notes_header,
            || sidebars.notes_header.clone(),
        );
        self.controls.set(sidebars.controls);
        self.notebook_switcher.set_when_changed(
            |held| *held == sidebars.notebook_switcher,
            || sidebars.notebook_switcher.clone(),
        );
    }
}

impl NotebookShell {
    /// The values the notes sidebar's look and the notebook switcher's look are worked out from, made for them, each
    /// written as the note list is placed, the only time the header, the controls and the notebook switcher
    /// change, and as the warm-up puts the sidebars back.
    pub fn keep_placed_notes_sidebar(&mut self) -> PlacedNotesSidebar {
        let placed = PlacedNotesSidebar::of(&self.sidebars);
        self.placed_notes_sidebar = Some(placed);
        placed
    }

    pub(super) fn write_placed_notes_sidebar(&self) {
        if let Some(placed) = self.placed_notes_sidebar {
            placed.write(&self.sidebars);
        }
    }
}
