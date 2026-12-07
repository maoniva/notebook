use host_contract::PlatformPasteControl;
use interface_kit::{BarComing, PlacedRow, bar_coming};
use notebook_toolbar::{ToolbarGrowth, ToolbarProps};
use reactive_values::Reactive;

use super::SharedShell;
use crate::shell::NotebookShell;

#[derive(Clone, Copy, Debug)]
pub(super) struct ToolbarValues {
    bar: Reactive<PlacedRow>,
    menu: Reactive<PlacedRow>,
    coming: BarComing,
    growth: Reactive<ToolbarGrowth>,
    paste_control: Reactive<Option<PlatformPasteControl>>,
}

impl ToolbarValues {
    pub(super) fn of(shell: &SharedShell) -> Self {
        let coming = bar_coming("toolbar coming");
        shell.borrow_mut().keep_toolbar_coming(coming);
        let shell = shell.borrow();
        Self {
            bar: Reactive::new("toolbar bar look", shell.toolbar_bar_look()),
            menu: Reactive::new("toolbar menu look", shell.toolbar_menu_look()),
            coming,
            growth: Reactive::new("toolbar growth", shell.toolbar_growth()),
            paste_control: Reactive::new("toolbar paste control", shell.paste_control_drawn()),
        }
    }

    pub(super) fn stamp(self, shell: &NotebookShell) {
        self.bar.set(shell.toolbar_bar_look());
        self.menu.set(shell.toolbar_menu_look());
        self.growth.set(shell.toolbar_growth());
        self.paste_control.set(shell.paste_control_drawn());
    }

    pub(super) const fn props(self) -> ToolbarProps {
        ToolbarProps {
            bar: self.bar,
            menu: self.menu,
            coming: self.coming,
            growth: self.growth,
            paste_control: self.paste_control,
        }
    }
}
