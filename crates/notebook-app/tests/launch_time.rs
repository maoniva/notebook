use std::ffi::OsStr;
use std::time::Duration;

use host_contract::{Key, KeyEvent, KeyState, ModifierKey, Modifiers};
use notebook_app::fixed_launch_time;
use notebook_model::Time;

use crate::support::{LAUNCH_TIME, WINDOW, open_library_file, open_small_library_with};

#[test]
fn a_launch_time_given_in_milliseconds_is_the_time_the_program_launches_at() {
    assert_eq!(
        fixed_launch_time(Some(OsStr::new("1795348800000"))),
        Some(Time::from_unix_millis(1_795_348_800_000))
    );
}

#[test]
fn without_a_launch_time_that_reads_as_a_number_the_program_launches_at_the_wall_clocks_time() {
    assert_eq!(
        [None, Some(OsStr::new("noon"))].map(fixed_launch_time),
        [None, None]
    );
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
        (made_ids[0][0] < made_ids[0][1], made_ids[0] == made_ids[1]),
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

#[derive(Clone, Debug, Default)]
struct MessagesSent(std::sync::Arc<std::sync::Mutex<Vec<notebook_sync_contract::ToEngine>>>);

impl notebook_sync_contract::SyncEngineLink for MessagesSent {
    fn send(
        &self,
        message: notebook_sync_contract::ToEngine,
    ) -> Result<(), notebook_sync_contract::SyncEngineEnded> {
        self.0.lock().expect("the messages").push(message);
        Ok(())
    }

    fn try_receive(&self) -> Option<notebook_sync_contract::ToApp> {
        None
    }

    fn wake_on_message(&self, _wake: notebook_sync_contract::EngineWake) {}
}

#[test]
fn a_program_whose_clock_stands_still_closes_its_sync_engine_and_says_why() {
    let test_folder = crate::support::new_test_folder();
    let storage = notebook_test_support::start_storage_that_answers_at_once()
        .expect("the storage thread starts");
    let app = notebook_app::NotebookApp::new(
        storage,
        test_folder.path().join("library.sqlite"),
        LAUNCH_TIME,
        0,
    )
    .with_clock_standing_still();
    let sent = MessagesSent::default();
    let (_program, refused) = notebook_app::ProgramApp {
        app,
        frame_log: None,
    }
    .syncing_through(
        Some(notebook_sync_contract::SyncEngine::over(sent.clone())),
        notebook_app::KeyStoreServices::of_tests(),
    );

    assert_eq!(
        refused.map(|refused| refused.to_string()),
        Some(
            "sync is off: the clock stands still at NOTEBOOK_LAUNCH_TIME, so new ids are numbered 1, 2, 3 as on \
             any other device whose clock stands still, and would clash"
                .to_owned()
        )
    );
    assert_eq!(
        *sent.0.lock().expect("the messages"),
        [notebook_sync_contract::ToEngine::Close]
    );
}
