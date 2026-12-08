use host_contract::PlatformPasteControl;
use interface_kit::{BarComing, ControlDescriptions, PlacedRow, bar_coming};
use notebook_toolbar::{ToolbarComingAndGoing, ToolbarProps};
use part_timing::time_part;
use reactive_values::Reactive;

use super::{AppNews, SharedShell};
use crate::shell::NotebookShell;

const TOOLBAR_DESCRIPTIONS: &str = "toolbar_descriptions";

#[derive(Clone, Copy, Debug)]
pub(super) struct ToolbarValues {
    bar: Reactive<PlacedRow>,
    menu: Reactive<PlacedRow>,
    coming_progress: BarComing,
    coming_motion: Reactive<ToolbarComingAndGoing>,
    paste_control: Reactive<Option<PlatformPasteControl>>,
    takes_pointer: Reactive<bool>,
    input_bar: Reactive<PlacedRow>,
    input_menu: Reactive<PlacedRow>,
    described: Reactive<ControlDescriptions>,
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
            takes_pointer: Reactive::new("toolbar takes pointer", shell.toolbar_placed()),
            input_bar: Reactive::new("toolbar input bar", shell.toolbar_input_bar()),
            input_menu: Reactive::new("toolbar input menu", shell.toolbar_input_menu()),
            described: Reactive::new("toolbar described", shell.toolbar_descriptions()),
        }
    }

    pub(super) fn stamp(self, shell: &NotebookShell) {
        self.bar.set(shell.toolbar_placed_bar());
        self.menu.set(shell.toolbar_placed_menu());
        self.coming_motion.set(shell.toolbar_coming_and_going());
        self.paste_control.set(shell.paste_control_drawn());
        self.takes_pointer.set(shell.toolbar_placed());
        self.input_bar.set(shell.toolbar_input_bar());
        self.input_menu.set(shell.toolbar_input_menu());
        self.described.set(time_part(TOOLBAR_DESCRIPTIONS, || {
            shell.toolbar_descriptions()
        }));
    }

    pub(super) const fn props(self) -> ToolbarProps<AppNews> {
        ToolbarProps {
            bar: self.bar,
            menu: self.menu,
            coming_progress: self.coming_progress,
            coming_motion: self.coming_motion,
            paste_control: self.paste_control,
            takes_pointer: self.takes_pointer,
            input_bar: self.input_bar,
            input_menu: self.input_menu,
            described: self.described,
            pointer: AppNews::ToolbarPointer,
        }
    }
}
