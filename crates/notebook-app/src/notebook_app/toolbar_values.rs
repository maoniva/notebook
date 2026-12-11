use interface_kit::{BarComing, bar_coming};
use notebook_toolbar::{MoreMenu, ToolbarBarValues, ToolbarComingAndGoing, ToolbarProps};
use reactive_values::Reactive;

use super::host_values::HostValues;
use super::{AppNews, SharedShell};
use crate::shell::NotebookShell;

#[derive(Clone, Copy, Debug)]
pub(super) struct ToolbarValues {
    bar_shown: Reactive<bool>,
    bar: ToolbarBarValues,
    menu: Reactive<Option<MoreMenu>>,
    coming_progress: BarComing,
    coming_motion: Reactive<ToolbarComingAndGoing>,
    takes_pointer: Reactive<bool>,
}

impl ToolbarValues {
    pub(super) fn of(shell: &SharedShell, host: HostValues) -> Self {
        let coming = bar_coming("toolbar coming");
        let bar = ToolbarBarValues::new(host.paper);
        shell.borrow_mut().keep_toolbar_coming(coming);
        shell.borrow_mut().keep_toolbar_row_offset(bar);
        let shell = shell.borrow();
        shell.stamp_toolbar_bar(bar);
        Self {
            bar_shown: Reactive::new("toolbar bar shown", shell.toolbar_bar_shown()),
            bar,
            menu: Reactive::new("toolbar open menu", shell.toolbar_open_menu().cloned()),
            coming_progress: coming,
            coming_motion: Reactive::new(
                "toolbar coming and going",
                shell.toolbar_coming_and_going(),
            ),
            takes_pointer: Reactive::new("toolbar takes pointer", shell.toolbar_placed()),
        }
    }

    pub(super) fn stamp(self, shell: &NotebookShell) {
        self.bar_shown.set(shell.toolbar_bar_shown());
        shell.stamp_toolbar_bar(self.bar);
        self.menu.set_when_changed(
            |held| held.as_ref() == shell.toolbar_open_menu(),
            || shell.toolbar_open_menu().cloned(),
        );
        self.coming_motion.set(shell.toolbar_coming_and_going());
        self.takes_pointer.set(shell.toolbar_placed());
    }

    pub(super) const fn props(self) -> ToolbarProps<AppNews> {
        ToolbarProps {
            bar_shown: self.bar_shown,
            bar: self.bar,
            menu: self.menu,
            coming_progress: self.coming_progress,
            coming_motion: self.coming_motion,
            takes_pointer: self.takes_pointer,
            control_pressed: AppNews::ToolbarControlPressed,
            edit_menu_asked: || AppNews::EditMenuAsked,
        }
    }
}
