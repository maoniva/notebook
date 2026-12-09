use host_contract::{KeyState, ModifierKey, Modifiers};
use host_test::TestHost;
use notebook_app::NotebookApp;
use notebook_editor::OpenSidebars;

use crate::support::{WIDE_WINDOW, character_key, open_small_library_with};

const NOTE_ROWS: &str = "note rows";
const NOTE_LIST_LOOK: &str = "note list look";

fn type_key(host: &mut TestHost<NotebookApp>, character: &str, modifiers: Modifiers) {
    for state in [KeyState::Pressed, KeyState::Released] {
        host.send_key(character_key(character, modifiers, state));
    }
    host.refresh();
}

fn open_with_the_notes_sidebar() -> (TestHost<NotebookApp>, notebook_test_support::ScratchFolder) {
    let (mut host, library_folder) = open_small_library_with(WIDE_WINDOW, |app| {
        app.with_sidebars_at_first_launch(OpenSidebars {
            notes: true,
            info: false,
        })
    });
    host.refresh();
    (host, library_folder)
}

#[test]
fn the_note_rows_run_again_only_when_the_rows_change_counted_by_the_app_since_a_run_to_the_same_rows_changes_no_frame()
 {
    let (mut host, _library_folder) = open_with_the_notes_sidebar();
    let runs_at_the_start = host.app().derived_value_runs(NOTE_ROWS);

    for _ in 0..3 {
        type_key(&mut host, "n", Modifiers::NONE);
    }
    let runs_after_typing = host.app().derived_value_runs(NOTE_ROWS);
    type_key(&mut host, "n", Modifiers::NONE.with(ModifierKey::Control));

    assert_eq!(
        (
            runs_at_the_start,
            runs_after_typing,
            host.app().derived_value_runs(NOTE_ROWS)
        ),
        (Some(2), Some(2), Some(3))
    );
}

#[test]
fn the_note_list_look_runs_again_only_when_a_source_of_it_changes_counted_by_the_app_since_a_run_to_the_same_look_changes_no_frame()
 {
    let (mut host, _library_folder) = open_with_the_notes_sidebar();
    let runs_at_the_start = host.app().derived_value_runs(NOTE_LIST_LOOK);

    for _ in 0..3 {
        type_key(&mut host, "n", Modifiers::NONE);
    }
    let runs_after_typing = host.app().derived_value_runs(NOTE_LIST_LOOK);
    type_key(&mut host, "n", Modifiers::NONE.with(ModifierKey::Control));

    assert_eq!(
        (
            runs_at_the_start,
            runs_after_typing,
            host.app().derived_value_runs(NOTE_LIST_LOOK)
        ),
        (Some(2), Some(2), Some(3))
    );
}

#[test]
fn a_name_that_is_no_derived_value_of_the_app_has_no_runs() {
    let (mut host, _library_folder) = open_small_library_with(WIDE_WINDOW, |app| app);
    host.refresh();

    assert_eq!(host.app().derived_value_runs("no such value"), None);
}
