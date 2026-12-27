use std::time::Duration;

use geometry::{Point, Size};
use host_contract::{
    Appearance, InputOffset, InputSelection, KeyState, ModifierKey, Modifiers, PointerPhase,
    ServiceResult,
};
use host_test::{TestHost, ios_state};
use notebook_app::NotebookApp;
use notebook_editor::OpenSidebars;

use crate::support::{
    WIDE_WINDOW, WINDOW, character_key, described_control, mouse, open_small_library_on,
    open_small_library_with,
};

const LAYOUT_SETTINGS: &str = "layout settings";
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
    let button = middle_of_control(&host, "notes sidebar note list filter");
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

type RunsAtEachPoint = (&'static str, [Option<u64>; 3]);

fn runs_at_the_start_after_typing_and_after<const COUNT: usize>(
    host: &mut TestHost<NotebookApp>,
    names: [&'static str; COUNT],
    change: impl FnOnce(&mut TestHost<NotebookApp>),
) -> [RunsAtEachPoint; COUNT] {
    host.refresh();
    let runs = |host: &TestHost<NotebookApp>| names.map(|name| host.app().derived_value_runs(name));
    let at_the_start = runs(host);
    for _ in 0..3 {
        type_key(host, "n", Modifiers::NONE);
    }
    let after_typing = runs(host);
    change(host);
    host.refresh();
    let after_the_change = runs(host);
    std::array::from_fn(|index| {
        (
            names[index],
            [
                at_the_start[index],
                after_typing[index],
                after_the_change[index],
            ],
        )
    })
}

#[test]
fn what_is_drawn_beside_the_notebook_view_runs_only_when_a_source_changes_counted_by_the_app_as_no_frame_shows_it()
 {
    let (mut host, _library_folder) = open_small_library_with(WIDE_WINDOW, |app| {
        app.with_sidebars_at_first_launch(OpenSidebars {
            notes: true,
            info: true,
        })
    });

    let runs = runs_at_the_start_after_typing_and_after(
        &mut host,
        [
            "paper",
            "primary pointer",
            "notes sidebar panel drawn",
            "info sidebar panel drawn",
            "notes sidebar button drawn",
            "info sidebar button drawn",
        ],
        |host| {
            let mut wider_and_dark = host.state().clone();
            wider_and_dark.area.size.width += 40.0;
            wider_and_dark.preferences.appearance = Appearance::Dark;
            host.set_state(wider_and_dark);
        },
    );

    assert_eq!(
        runs,
        [
            ("paper", [Some(1), Some(1), Some(2)]),
            ("primary pointer", [Some(1), Some(1), Some(2)]),
            ("notes sidebar panel drawn", [Some(1), Some(1), Some(2)]),
            ("info sidebar panel drawn", [Some(1), Some(1), Some(2)]),
            ("notes sidebar button drawn", [Some(2), Some(2), Some(3)]),
            ("info sidebar button drawn", [Some(2), Some(2), Some(3)]),
        ]
    );
}

#[test]
fn what_is_drawn_on_the_strip_runs_only_when_a_source_changes_counted_by_the_app_as_no_frame_shows_it()
 {
    let (mut host, _library_folder) = open_small_library_on(ios_state(WINDOW));

    let runs = runs_at_the_start_after_typing_and_after(
        &mut host,
        [
            "covered top fade",
            "strip bottom fade",
            "strip paper",
            "strip list fades",
        ],
        |host| {
            let mut covered = host.state().clone();
            covered.area.covered.top = 47.0;
            covered.area.covered.bottom = 34.0;
            host.set_state(covered);
        },
    );

    assert_eq!(
        runs,
        [
            ("covered top fade", [Some(1), Some(1), Some(2)]),
            ("strip bottom fade", [Some(1), Some(1), Some(2)]),
            ("strip paper", [Some(1), Some(1), Some(2)]),
            ("strip list fades", [Some(1), Some(1), Some(2)]),
        ]
    );
}

#[test]
fn the_toolbar_s_width_and_paste_control_run_only_while_it_shows_and_a_source_changes_counted_by_the_app_as_no_frame_shows_it()
 {
    let (mut host, _library_folder) = open_small_library_on(ios_state(Size::new(390.0, 844.0)));
    let runs = |host: &TestHost<NotebookApp>| {
        ["toolbar width", "toolbar paste control"].map(|name| host.app().derived_value_runs(name))
    };
    host.refresh();
    type_key(&mut host, "n", Modifiers::NONE);
    let hidden = runs(&host);

    select_the_letter_before_the_caret(&mut host);
    host.send_edit_menu_wanted(false);
    host.refresh();
    answer_the_clipboard(&mut host);
    for _ in 0..4 {
        host.advance_time(Duration::from_millis(500));
        host.refresh();
    }
    assert!(host.app().drawn_toolbar().is_some(), "the toolbar shows");
    let shown = runs(&host);

    for _ in 0..3 {
        host.send_key(character_key("n", Modifiers::NONE, KeyState::Released));
        host.force_frame();
    }
    let with_no_source_changed = runs(&host);

    let mut wider_and_dark = host.state().clone();
    wider_and_dark.area.size.width += 40.0;
    wider_and_dark.preferences.appearance = Appearance::Dark;
    host.set_state(wider_and_dark);
    host.refresh();

    assert_eq!(
        [hidden, shown, with_no_source_changed, runs(&host)],
        [
            [Some(0), Some(0)],
            [Some(2), Some(1)],
            [Some(2), Some(1)],
            [Some(3), Some(2)],
        ]
    );
}

fn select_the_letter_before_the_caret(host: &mut TestHost<NotebookApp>) {
    let caret = host
        .text_input()
        .expect("the notebook view holds text input")
        .selection()
        .head;
    host.set_selection(InputSelection {
        anchor: InputOffset(caret.0 - 1),
        head: caret,
    });
}

fn answer_the_clipboard(host: &mut TestHost<NotebookApp>) {
    for id in host.unanswered_services().to_vec() {
        host.answer_service(id, ServiceResult::ClipboardChecked(true));
    }
}

#[test]
fn the_layout_settings_run_again_only_when_a_setting_in_effect_changes_counted_by_the_app_as_no_frame_shows_it()
 {
    let (mut host, _library_folder) = open_with_the_notes_sidebar();
    let control = Modifiers::NONE.with(ModifierKey::Control);
    let runs_at_the_start = host.app().derived_value_runs(LAYOUT_SETTINGS);

    type_key(&mut host, "n", Modifiers::NONE);
    type_key(&mut host, "0", control);
    let runs_after_keys_that_change_no_setting = host.app().derived_value_runs(LAYOUT_SETTINGS);
    type_key(&mut host, "=", control);

    assert_eq!(
        (
            runs_at_the_start,
            runs_after_keys_that_change_no_setting,
            host.app().derived_value_runs(LAYOUT_SETTINGS),
            host.app().text_size()
        ),
        (Some(1), Some(1), Some(2), 18)
    );
}
