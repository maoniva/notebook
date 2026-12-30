use reactive_values::Readable;

use super::{RootValues, SharedShell};
use crate::interface_values::stamp_interface_values;
use crate::shell::NotebookShell;

pub(super) fn stamp_values(shell: &SharedShell, values: &RootValues) {
    shell
        .borrow_mut()
        .forget_outdated_overlays_and_take_typing_back();
    shell.borrow_mut().draw_notebook_view_when_due();
    stamp_shell_values(&shell.borrow(), values);
    values.notes_found.with(|_| ());
    shell.borrow_mut().send_search_asked();
}

fn stamp_shell_values(shell: &NotebookShell, values: &RootValues) {
    stamp_interface_values(shell.interface_model(), &values.interface);
    values.settings.stamp(shell);
    values.search_asked_again.set(shell.search_asked_again());
    values.note_list.stamp(shell);
    values.notes_sidebar.stamp(shell);
    values.marked_note_row.set(shell.marked_note_row());
    values.revealed_note_row.set(shell.revealed_note_row());
    values.glided_note_row.set(shell.glided_note_row());
    values.info_sidebar_look.set_when_changed(
        |held| shell.info_sidebar_look_is(held),
        || shell.info_sidebar_look(),
    );
    values.info_sidebar_notes.set_when_changed(
        |held| held.as_slice() == shell.info_sidebar_notes(),
        || shell.info_sidebar_notes().to_vec(),
    );
    values.context_menu.stamp(shell);
    values.spelling_bar.stamp(shell.placed_spelling_bar());
    values.warm_up_dialog.stamp(shell);
    values.host.stamp(shell);
    values.strip.stamp(shell);
    values.strip_pan_may_start.set(shell.strip_pan_may_start());
    values.sidebars_beside.set(shell.sidebars_beside());
    values.sidebar_chrome.stamp(shell);
    values.toolbar.stamp(shell);
    values.notebook_view.stamp(shell);
    values.new_note_control.stamp(shell);
}
