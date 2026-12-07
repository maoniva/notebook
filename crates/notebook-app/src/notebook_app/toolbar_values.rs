use host_contract::PlatformPasteControl;
use interface_kit::{BarComing, PlacedRow, bar_coming};
use notebook_toolbar::{ToolbarComingAndGoing, ToolbarProps};
use reactive_values::Reactive;

use super::SharedShell;
use crate::shell::NotebookShell;

#[derive(Clone, Copy, Debug)]
pub(super) struct ToolbarValues {
    bar: Reactive<PlacedRow>,
    menu: Reactive<PlacedRow>,
    coming_progress: BarComing,
    coming_motion: Reactive<ToolbarComingAndGoing>,
    paste_control: Reactive<Option<PlatformPasteControl>>,
}

impl ToolbarValues {
    pub(super) fn of(shell: &SharedShell) -> Self {
        let coming = bar_coming("toolbar coming");
        shell.borrow_mut().keep_toolbar_coming(coming);
        let shell = shell.borrow();
        Self {
            bar: Reactive::new("toolbar placed bar", shell.toolbar_placed_bar()),
            menu: Reactive::new("toolbar placed menu", shell.toolbar_placed_menu()),
            coming_progress: coming,
            coming_motion: Reactive::new(
                "toolbar coming and going",
                shell.toolbar_coming_and_going(),
            ),
            paste_control: Reactive::new("toolbar paste control", shell.paste_control_drawn()),
        }
    }

    pub(super) fn stamp(self, shell: &NotebookShell) {
        self.bar.set(shell.toolbar_placed_bar());
        self.menu.set(shell.toolbar_placed_menu());
        self.coming_motion.set(shell.toolbar_coming_and_going());
        self.paste_control.set(shell.paste_control_drawn());
    }

    pub(super) const fn props(self) -> ToolbarProps {
        ToolbarProps {
            bar: self.bar,
            menu: self.menu,
            coming_progress: self.coming_progress,
            coming_motion: self.coming_motion,
            paste_control: self.paste_control,
        }
    }
}
