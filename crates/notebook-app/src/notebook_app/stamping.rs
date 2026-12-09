use part_timing::time_part;
use reactive_values::Readable;

use super::{RootValues, SharedShell};
use crate::interface_values::stamp_interface_values;
use crate::shell::NotebookShell;

const NOTE_LIST_LOOK: &str = "note_list_look";

pub(super) fn stamp_values(shell: &SharedShell, values: &RootValues) {
    shell.borrow_mut().forget_overlays_of_openers_gone();
    shell.borrow_mut().draw_notebook_view_when_due();
    stamp_shell_values(&shell.borrow(), values);
    values.notes_found.with(|_| ());
    shell.borrow_mut().send_search_asked();
}

fn stamp_shell_values(shell: &NotebookShell, values: &RootValues) {
    stamp_interface_values(shell.interface_model(), &values.interface);
    values.search_asked_again.set(shell.search_asked_again());
    values.notes_sidebar.set(shell.notes_sidebar_look());
    values.notebook_switcher.set(shell.notebook_switcher_look());
    values
        .note_list
        .set(time_part(NOTE_LIST_LOOK, || shell.note_list_look()));
    if values.note_rows_revision.get() != shell.note_rows_revision() {
        values.note_rows_revision.set(shell.note_rows_revision());
        values.note_rows.set(shell.note_rows());
    }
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
    values.sidebars_on_strip.set(shell.sidebars_on_strip());
    values.strip_pan_may_start.set(shell.strip_pan_may_start());
    values.sidebars_beside.set(shell.sidebars_beside());
    values.side_panels_place.set(shell.side_panels_place());
    values.sidebar_chrome.stamp(shell);
    values.toolbar.stamp(shell);
    values.notebook_view.stamp(shell);
    values.chrome.stamp(shell);
    values.new_note_control.stamp(shell);
}
