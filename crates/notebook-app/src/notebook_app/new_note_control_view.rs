use interface_kit::{View, shown_when};
use reactive_values::Reactive;

use super::{AppNews, WHOLE_AREA};
use crate::new_note_bar::NewNoteBarValues;
use crate::shell::NotebookShell;

#[derive(Clone, Copy, Debug)]
pub(super) struct NewNoteControlValues {
    bar: NewNoteBarValues,
    at_root: Reactive<bool>,
}

impl NewNoteControlValues {
    pub(super) fn of(shell: &NotebookShell) -> Self {
        Self {
            bar: NewNoteBarValues::of(&shell.new_note_bar()),
            at_root: Reactive::new("new note control at root", !shell.sidebars_on_strip()),
        }
    }

    pub(super) fn stamp(self, shell: &NotebookShell) {
        self.bar.stamp(&shell.new_note_bar());
        self.at_root.set(!shell.sidebars_on_strip());
    }

    pub(super) fn view_at_root(self) -> View<AppNews> {
        shown_when(
            self.at_root,
            "new note control at root",
            self,
            Self::view_in_pane,
        )
        .style(WHOLE_AREA)
    }

    pub(super) fn view_in_pane(self) -> View<AppNews> {
        shown_when(self.bar.drawn(), "new note control", self.bar, |bar| {
            bar.view(AppNews::NewNoteControlPressed)
        })
        .hovered_as_it_shows()
        .named("new note control when shown")
        .style(WHOLE_AREA)
    }
}
