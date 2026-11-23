use std::ffi::OsStr;
use std::time::Duration;

use host_contract::{Key, KeyEvent, KeyState, ModifierKey, Modifiers};
use notebook_app::launch_time_given;
use notebook_model::Time;

use crate::support::{LAUNCH_TIME, WINDOW, open_library_file, open_small_library_with};

#[test]
fn a_launch_time_given_in_milliseconds_is_the_time_the_program_launches_at() {
    assert_eq!(
        launch_time_given(Some(OsStr::new("1795348800000"))),
        Time::from_unix_millis(1_795_348_800_000)
    );
}

#[test]
fn without_a_launch_time_that_reads_as_a_number_the_program_launches_at_the_wall_clocks_time() {
    let before = notebook_app::wall_clock();
    for given in [None, Some(OsStr::new("noon"))] {
        assert!(launch_time_given(given) >= before);
    }
}

fn press_new_note(host: &mut host_test::TestHost<notebook_app::NotebookApp>) {
    for state in [KeyState::Pressed, KeyState::Released] {
        host.send_key(KeyEvent {
            key: Key::Character("n".to_owned()),
            state,
            repeat: false,
            modifiers: Modifiers::NONE.with(ModifierKey::Control),
            text: None,
        });
    }
}

#[test]
fn with_the_clock_standing_still_notes_made_minutes_apart_are_made_at_the_launch_time_one_after_another()
 {
    let (mut host, _library_folder) =
        open_small_library_with(WINDOW, notebook_app::NotebookApp::with_clock_standing_still);
    host.refresh();
    let notes_before = host.app().notes().len();
    for text in ["first", "second"] {
        host.advance_time(Duration::from_secs(90));
        press_new_note(&mut host);
        host.commit_text(text);
        host.refresh();
    }

    let made: Vec<(Time, Option<String>)> = host.app().notes()[notes_before..]
        .iter()
        .map(|note| (note.created, note.preview.clone()))
        .collect();
    assert_eq!(
        made,
        vec![
            (LAUNCH_TIME, Some("first".to_owned())),
            (
                Time::from_unix_millis(1_790_000_000_001),
                Some("second".to_owned())
            )
        ]
    );
}

fn saved_previews(library_folder: &notebook_test_support::ScratchFolder) -> Vec<Option<String>> {
    let mut reader = open_library_file(
        &library_folder.path().join("library.sqlite"),
        WINDOW,
        |app| app,
    );
    reader.refresh();
    reader
        .app()
        .notes()
        .iter()
        .rev()
        .take(1)
        .map(|note| note.preview.clone())
        .collect()
}

#[test]
fn with_the_clock_standing_still_notes_made_one_after_another_have_ids_in_that_order() {
    let mut made_ids = Vec::new();
    for _ in 0..2 {
        let (mut host, _library_folder) =
            open_small_library_with(WINDOW, notebook_app::NotebookApp::with_clock_standing_still);
        host.refresh();
        let notes_before = host.app().notes().len();
        for text in ["first", "second"] {
            press_new_note(&mut host);
            host.commit_text(text);
            host.refresh();
        }
        let ids: Vec<_> = host.app().notes()[notes_before..]
            .iter()
            .map(|note| note.id)
            .collect();
        made_ids.push(ids);
    }

    assert_eq!(
        (
            made_ids[0][0] < made_ids[0][1],
            &made_ids[0] == &made_ids[1]
        ),
        (true, true)
    );
}

#[test]
fn with_the_clock_standing_still_typing_is_saved_a_pause_after_the_last_key() {
    let (mut host, library_folder) =
        open_small_library_with(WINDOW, notebook_app::NotebookApp::with_clock_standing_still);
    host.refresh();
    host.advance_time(Duration::from_secs(90));
    press_new_note(&mut host);
    host.commit_text("typed");
    host.advance_time(Duration::from_millis(400));
    let saved_during_the_pause = saved_previews(&library_folder);
    host.advance_time(Duration::from_millis(600));
    let saved_after_the_pause = saved_previews(&library_folder);

    assert_eq!(
        (saved_during_the_pause, saved_after_the_pause),
        (
            vec![Some(
                "Small while train started started kept fiancée new started w".to_owned()
            )],
            vec![Some("typed".to_owned())]
        )
    );
}
