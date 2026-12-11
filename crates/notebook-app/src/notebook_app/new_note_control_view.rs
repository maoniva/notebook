use interface_kit::{View, shown_when};
use reactive_values::Reactive;

use super::{AppNews, WHOLE_AREA};
use crate::new_note_bar::{NewNoteBar, NewNoteBarValues};
use crate::shell::NotebookShell;

#[derive(Clone, Copy, Debug)]
pub(super) struct NewNoteControlValues {
    bar: NewNoteBarValues,
    shown_at_root: Reactive<bool>,
    shown_in_pane: Reactive<bool>,
}

impl NewNoteControlValues {
    pub(super) fn of(shell: &NotebookShell) -> Self {
        let bar = shell.new_note_bar();
        let on_strip = shell.sidebars_on_strip();
        Self {
            bar: NewNoteBarValues::of(bar.unwrap_or(&NewNoteBar::HIDDEN)),
            shown_at_root: Reactive::new(
                "new note control shown at root",
                bar.is_some() && !on_strip,
            ),
            shown_in_pane: Reactive::new(
                "new note control shown in pane",
                bar.is_some() && on_strip,
            ),
        }
    }

    pub(super) fn stamp(self, shell: &NotebookShell) {
        let bar = shell.new_note_bar();
        let on_strip = shell.sidebars_on_strip();
        self.shown_at_root.set(bar.is_some() && !on_strip);
        self.shown_in_pane.set(bar.is_some() && on_strip);
        if let Some(bar) = bar {
            self.bar.stamp(bar);
        }
    }

    pub(super) fn view_at_root(self) -> View<AppNews> {
        self.view_shown_when(self.shown_at_root)
    }

    pub(super) fn view_in_pane(self) -> View<AppNews> {
        self.view_shown_when(self.shown_in_pane)
    }

    fn view_shown_when(self, shown: Reactive<bool>) -> View<AppNews> {
        shown_when(shown, "new note control", self.bar, |bar| {
            bar.view(AppNews::NewNoteControlPressed)
        })
        .hovered_as_it_shows()
        .named("new note control when shown")
        .style(WHOLE_AREA)
    }
}
