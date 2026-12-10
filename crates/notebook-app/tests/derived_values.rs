use geometry::Point;
use host_contract::{KeyState, ModifierKey, Modifiers, PointerPhase};
use host_test::{TestHost, ios_state};
use notebook_app::NotebookApp;
use notebook_editor::OpenSidebars;

use crate::support::{
    WIDE_WINDOW, WINDOW, character_key, described_control, mouse, open_small_library_on,
    open_small_library_with,
};

const NOTE_ROWS: &str = "note rows";
const NOTE_LIST_LOOK: &str = "note list look";
const NOTES_SIDEBAR_LOOK: &str = "notes sidebar look";
const NOTEBOOK_SWITCHER_LOOK: &str = "notebook switcher look";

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
fn the_note_rows_run_again_only_when_the_rows_change_counted_by_the_app_as_no_frame_shows_it() {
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
fn the_note_list_look_runs_only_when_a_source_changes_counted_by_the_app_as_no_frame_shows_it() {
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
fn the_notebook_switcher_look_runs_only_when_a_source_changes_counted_by_the_app_as_no_frame_shows_it()
 {
    let (mut host, _library_folder) = open_with_the_notes_sidebar();
    let runs_at_the_start = host.app().derived_value_runs(NOTEBOOK_SWITCHER_LOOK);

    for _ in 0..3 {
        type_key(&mut host, "n", Modifiers::NONE);
    }
    let runs_after_typing = host.app().derived_value_runs(NOTEBOOK_SWITCHER_LOOK);
    type_key(&mut host, "n", Modifiers::NONE.with(ModifierKey::Control));

    assert_eq!(
        (
            runs_at_the_start,
            runs_after_typing,
            host.app().derived_value_runs(NOTEBOOK_SWITCHER_LOOK)
        ),
        (Some(2), Some(2), Some(3))
    );
}

#[test]
fn the_notes_sidebar_look_runs_only_when_a_source_changes_counted_by_the_app_as_no_frame_shows_it()
{
    let (mut host, _library_folder) = open_with_the_notes_sidebar();
    let runs_at_the_start = host.app().derived_value_runs(NOTES_SIDEBAR_LOOK);

    for _ in 0..3 {
        type_key(&mut host, "n", Modifiers::NONE);
    }
    let runs_after_typing = host.app().derived_value_runs(NOTES_SIDEBAR_LOOK);
    let button = middle_of_control(&host, "notes sidebar note order");
    host.send_pointer(mouse(PointerPhase::Down, button.x, button.y));
    host.send_pointer(mouse(PointerPhase::Up, button.x, button.y));
    host.refresh();

    assert_eq!(
        (
            runs_at_the_start,
            runs_after_typing,
            host.app().derived_value_runs(NOTES_SIDEBAR_LOOK)
        ),
        (Some(1), Some(1), Some(2))
    );
}

fn middle_of_control(host: &TestHost<NotebookApp>, control: &str) -> Point {
    let rect = described_control(host, control).rect;
    Point::new(
        rect.origin.x + rect.size.width / 2.0,
        rect.origin.y + rect.size.height / 2.0,
    )
}

#[test]
fn a_name_that_is_no_derived_value_of_the_app_has_no_runs() {
    let (mut host, _library_folder) = open_small_library_with(WIDE_WINDOW, |app| app);
    host.refresh();

    assert_eq!(host.app().derived_value_runs("no such value"), None);
}

fn runs_of_each<const COUNT: usize>(
    names: [&'static str; COUNT],
    host: &TestHost<NotebookApp>,
) -> [(&'static str, Option<u64>); COUNT] {
    names.map(|name| (name, host.app().derived_value_runs(name)))
}

fn check_each_runs_for_a_wider_window_but_not_for_a_typed_key<const COUNT: usize>(
    mut host: TestHost<NotebookApp>,
    names: [&'static str; COUNT],
) {
    host.refresh();
    let at_the_start = runs_of_each(names, &host);

    for _ in 0..3 {
        type_key(&mut host, "n", Modifiers::NONE);
    }
    let after_typing = runs_of_each(names, &host);
    let mut wider = host.state();
    wider.area.size.width += 40.0;
    host.set_state(wider);
    host.refresh();
    let in_a_wider_window = runs_of_each(names, &host);

    assert_eq!(after_typing, at_the_start);
    for ((name, before), (_, after)) in after_typing.into_iter().zip(in_a_wider_window) {
        assert!(
            before.is_some_and(|before| before > 0) && after > before,
            "{name} runs to be drawn and again in a wider window: {before:?}, then {after:?}"
        );
    }
}

#[test]
fn what_is_drawn_beside_the_notebook_view_runs_only_when_a_source_changes_counted_by_the_app_as_no_frame_shows_it()
 {
    let (host, _library_folder) = open_small_library_with(WIDE_WINDOW, |app| {
        app.with_sidebars_at_first_launch(OpenSidebars {
            notes: true,
            info: true,
        })
    });

    check_each_runs_for_a_wider_window_but_not_for_a_typed_key(
        host,
        [
            "paper",
            "notes sidebar panel drawn",
            "info sidebar panel drawn",
            "notes sidebar button drawn",
            "info sidebar button drawn",
        ],
    );
}

#[test]
fn what_is_drawn_on_the_strip_runs_only_when_a_source_changes_counted_by_the_app_as_no_frame_shows_it()
 {
    let (host, _library_folder) = open_small_library_on(ios_state(WINDOW));

    check_each_runs_for_a_wider_window_but_not_for_a_typed_key(
        host,
        [
            "covered top fade",
            "strip bottom fade",
            "strip backing",
            "strip list fades",
        ],
    );
}
